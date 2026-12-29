//! What people have at home, and where it stands: with its back to a wall, never in front of a door or of a window that
//! it would hide, and always so that one gets from every door to every free place of the room. See rooms.rs.
//!
//! In the frame of whatever stands at a wall, x runs along that wall, z is 0 at it, and -z points into the room.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};

use crate::dice::Dice;
use crate::inside::Daylight;
use crate::masks;
use crate::mesh::{Kit, Paint, floor, look, room};
use crate::parts::Fill;
use crate::props::{Dye, Prop};
use crate::rack::Goods;
use crate::rooms::{DRY, HALF, OUT, Opens, Rect, TURNS, Use};

/// How large the cells are in which ways through a room are looked for, and how far whoever walks there keeps from
/// what stands there, both in metres.
const CELL: f32 = 0.12;
const BODY: f32 = 0.32;
/// So much of a floor may be out of reach at most, in square metres.
const LOST: f32 = 0.35;

const WOODS: [[u8; 3]; 5] = [[150, 104, 66], [112, 76, 50], [176, 136, 92], [92, 62, 44], [132, 92, 60]];
const WHITE: Paint = smooth([214, 210, 200], 90);
const STEEL: Paint = smooth([178, 180, 182], 170);
const DARK: Paint = smooth([34, 34, 37], 130);

const fn smooth(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.1).with([gloss, 0, 0])
}

/// What the people in a home like, and what they can pay for. All of its rooms go together.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Taste {
    walls: [[u8; 3]; 3],
    ground: ([u8; 3], u8),
    /// On the walls of the bathroom.
    tiles: [u8; 3],
    wood: Paint,
    /// The wood around ways without a door.
    pub frame: Paint,
    /// Whether the walls have a darker tone up to the height of one's hands, as in `room` of mesh.rs.
    tones: u8,
    /// Curtains, and what lies on beds and floors.
    cloth: [[u8; 3]; 2],
    /// From 0 for little to 1 for a villa.
    rich: f32,
    /// Whether there is another floor above, whose stairs are behind a door of the living room.
    upstairs: bool,
}

impl Taste {
    pub fn new(dice: &Dice, rich: f32, frame: Paint) -> Self {
        let mut dice = dice.fork(60);
        // Cream, the strong colours that one finds in many homes there, and the soft ones that people sleep in.
        let cream = dice.pick(&[[220, 206, 178], [212, 196, 164], [216, 204, 182]]);
        let strong = dice.pick(&[[148, 182, 164], [154, 176, 194], [222, 194, 142], [206, 164, 140], [184, 194, 142], [186, 170, 192], [208, 194, 160]]);
        let soft = dice.pick(&[[216, 196, 146], [212, 180, 152], [178, 196, 164], [170, 188, 192], [208, 176, 162], [196, 190, 150]]);
        let night = if dice.chance(0.7) { soft } else { cream };
        let walls = if dice.chance(0.25 + 0.35 * rich) { [cream, night, cream] } else { [strong, night, dice.pick(&[cream, strong])] };
        let (sand, grey, red, wood) = (([192, 174, 142], floor::CERAMIC), ([148, 146, 141], floor::GRANITE), ([156, 78, 54], floor::CLAY), ([164, 120, 80], floor::PLANKS));
        let ground = dice.weigh(&[(sand, 3.0), (([194, 186, 168], floor::CERAMIC), 0.8), (grey, 0.6 + rich), (red, 1.8 * (1.0 - rich)), (wood, 0.3 + 1.4 * rich)]);
        let tiles = dice.pick(&[[204, 196, 176], [140, 174, 180], [160, 184, 158], [194, 172, 140], [184, 152, 132]]);
        let cloth = [dice.pick(&[[176, 62, 48], [40, 92, 118], [206, 168, 92], [226, 220, 204], [96, 122, 88], [122, 76, 104]]), dice.pick(&[[226, 222, 210], [66, 82, 104], [172, 122, 74], [140, 52, 46], [98, 118, 96]])];
        let tones = if dice.fork(1).chance(0.55 - 0.45 * rich) { room::TWO_TONES } else { 0 };
        Self { walls, ground, tiles, tones, wood: Paint::new(look::WOOD, dice.pick(&WOODS)).aged(0.2), frame, cloth, rich, upstairs: false }
    }

    pub fn with_stairs(self, upstairs: bool) -> Self {
        Self { upstairs, ..self }
    }

    /// The paint of the walls of such a room.
    pub fn wall(&self, of: Use) -> Paint {
        let colour = match of {
            Use::Living | Use::Everything => self.walls[0],
            Use::Bedroom => self.walls[1],
            Use::Kitchen => self.walls[2],
            // Tiles up to the ceiling.
            Use::Bath => return Paint::new(look::FLOOR, self.tiles).aged(0.15).with([floor::CERAMIC + floor::LINES, 0, 0]),
        };
        Paint::new(look::PAINT, colour).aged(0.35 - 0.25 * self.rich).with([24, room::ROLLED, room::AT_HOME + if of == Use::Bedroom { 0 } else { self.tones }])
    }

    pub fn floor(&self, of: Use) -> Paint {
        let (colour, kind) = match of {
            Use::Kitchen if self.ground.1 == floor::PLANKS => ([186, 176, 158], floor::CERAMIC),
            Use::Bath => ([146, 140, 128], floor::GRANITE),
            _ => self.ground,
        };
        Paint::new(look::FLOOR, colour).aged(0.2).with([kind + floor::LINES, 0, 0])
    }

    /// The strip along the foot of a wall, and what lies in a doorway.
    pub fn foot(&self) -> Paint {
        smooth(self.ground.0, 90).shaded(0.82)
    }
}

/// Where along a wall something would like to stand.
#[derive(Clone, Copy, Debug)]
enum Wish {
    Corner,
    Middle,
    /// As close as possible to that place along it, and not much further away.
    At(f32),
}

/// Where something stands: the side of the room, and the place of its middle along that, as x or z of the room.
#[derive(Clone, Copy, Debug)]
struct Spot {
    side: usize,
    at: f32,
}

/// A room that is being furnished.
pub(crate) struct Setting<'a> {
    kit: Kit<'a>,
    /// Between its walls.
    area: Rect,
    high: f32,
    day: Daylight<'a>,
    taste: Taste,
    dice: Dice,
    /// What stands there, and what stays free.
    taken: Vec<Rect>,
    kept: Vec<Rect>,
    /// Right behind each door, where whoever comes in stands.
    doors: Vec<Vec2>,
    openings: Vec<(usize, Opens)>,
    /// Where a wall is covered up to the height of one's eyes: its side, and from where to where.
    covered: Vec<(usize, [f32; 2])>,
}

fn apart(a: &Rect, b: &Rect) -> bool {
    a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]
}

impl<'a> Setting<'a> {
    pub fn new(kit: Kit<'a>, area: Rect, high: f32, day: Daylight<'a>, taste: &Taste, openings: &[(usize, Opens)], dice: Dice) -> Self {
        let mut it = Self { kit, area, high, day, taste: *taste, dice, taken: Vec::new(), kept: Vec::new(), doors: Vec::new(), openings: openings.to_vec(), covered: Vec::new() };
        for (side, opens) in openings {
            let along = if side % 2 == 0 { opens.at.x } else { opens.at.y };
            let [a, b] = [along - 0.5 * opens.wide, along + 0.5 * opens.wide];
            let beside = if opens.is_way() { 0.08 } else { 0.24 };
            it.covered.push((*side, [a - beside, b + beside]));
            if opens.is_way() {
                it.kept.push(it.rect(*side, along, opens.wide + 0.1, [0.0, 1.0]));
                it.doors.push(opens.at - OUT[*side] * (HALF + 0.45));
            }
        }
        it
    }

    pub fn furnish(&mut self, of: Use) {
        match of {
            Use::Living => self.living(),
            Use::Bedroom => self.bedroom(),
            Use::Kitchen => self.kitchen(),
            Use::Bath => return self.bath(),
            Use::Everything => self.everything(),
        }
        self.on_the_walls(of);
    }

    fn own(&self, number: u32) -> Dice {
        self.dice.fork(number)
    }

    /// A rectangle before a side of the room: around that place along it, so wide, and between two distances from it.
    fn rect(&self, side: usize, at: f32, wide: f32, [near, far]: [f32; 2]) -> Rect {
        let ([x0, z0, x1, z1], (a, b)) = (self.area, (at - 0.5 * wide, at + 0.5 * wide));
        match side {
            0 => [a, z0 + near, b, z0 + far],
            1 => [x1 - far, a, x1 - near, b],
            2 => [a, z1 - far, b, z1 - near],
            _ => [x0 + near, a, x0 + far, b],
        }
    }

    /// From where to where a side runs, as x or z of the room, and how far away the opposite one is.
    fn along(&self, side: usize) -> ([f32; 2], f32) {
        let [x0, z0, x1, z1] = self.area;
        if side % 2 == 0 { ([x0, x1], z1 - z0) } else { ([z0, z1], x1 - x0) }
    }

    /// A place on the plan so far from a side.
    fn place(&self, spot: Spot, far: f32) -> Vec2 {
        let [x0, z0, x1, z1] = self.rect(spot.side, spot.at, 0.0, [far, far]);
        0.5 * vec2(x0 + x1, z0 + z1)
    }

    fn frame(&mut self, spot: Spot) -> Kit<'_> {
        let at = self.place(spot, 0.0);
        self.kit.at(vec3(at.x, 0.0, at.y), TURNS[spot.side])
    }

    /// How much light something gets there.
    fn light(&self, at: Vec2, high: f32) -> f32 {
        self.day.at(vec3(at.x, high, at.y), Vec3::Y)
    }

    /// The same frame for things that are built here instead of taken from the library.
    fn lit(&mut self, spot: Spot, far: f32, high: f32, build: impl FnOnce(&mut Kit<'_>)) {
        let share = self.light(self.place(spot, far), high).min(DRY);
        build(&mut self.frame(spot).in_shade(share));
    }

    /// The four sides in some order.
    fn sides(&self, dice: &mut Dice) -> [usize; 4] {
        let (first, turn) = (dice.below(4), if dice.chance(0.5) { 1 } else { 3 });
        std::array::from_fn(|it| (first + it * turn) % 4)
    }

    /// Whether one still gets from every door to every other one and to all of the floor that is free, once something
    /// stands there as well.
    fn leaves_ways(&self, new: &Rect) -> bool {
        let Some(first) = self.doors.first() else { return true };
        let [x0, z0, x1, z1] = [self.area[0] + BODY, self.area[1] + BODY, self.area[2] - BODY, self.area[3] - BODY];
        let [across, along] = [x1 - x0, z1 - z0].map(|it| (it / CELL).max(0.0) as usize + 1);
        let mut free = vec![true; across * along];
        for it in self.taken.iter().chain([new]) {
            let cells = |from: f32, to: f32, low: f32, count: usize| {
                let first = ((from - BODY - low) / CELL).ceil().max(0.0) as usize;
                first..(((to + BODY - low) / CELL).ceil().max(0.0) as usize).min(count)
            };
            for z in cells(it[1], it[3], z0, along) {
                for x in cells(it[0], it[2], x0, across) {
                    free[z * across + x] = false;
                }
            }
        }
        let cell = |at: Vec2| {
            let of = |at: f32, low: f32, count: usize| (((at - low) / CELL).round().max(0.0) as usize).min(count - 1);
            of(at.y, z0, along) * across + of(at.x, x0, across)
        };
        let mut next = vec![cell(*first)];
        while let Some(at) = next.pop() {
            if !std::mem::replace(&mut free[at], false) {
                continue;
            }
            let (x, z) = (at % across, at / across);
            next.extend([(x > 0).then(|| at - 1), (x + 1 < across).then_some(at + 1), (z > 0).then(|| at - across), (z + 1 < along).then_some(at + across)].into_iter().flatten());
        }
        // What is left was not reached.
        let lost = free.iter().filter(|it| **it).count() as f32 * CELL * CELL;
        lost < LOST && self.doors.iter().all(|it| !free[cell(*it)])
    }

    /// Finds a place for something with its back to one of these sides, so wide, high and deep, with so much free floor
    /// ahead of it.
    fn find(&mut self, [wide, high, deep]: [f32; 3], sides: &[usize], wish: Wish, ahead: f32, dice: &mut Dice) -> Option<Spot> {
        let turned = dice.chance(0.5);
        for &side in sides {
            let ([from, to], _) = self.along(side);
            let (a, b) = (from + 0.5 * wide + 0.02, to - 0.5 * wide - 0.02);
            if b < a {
                continue;
            }
            let steps = ((b - a) / 0.1) as usize + 1;
            let mut places: Vec<f32> = (0..=steps).map(|it| a + (b - a) * it as f32 / steps as f32).collect();
            let middle = match wish {
                Wish::Corner if turned => b,
                Wish::Corner => a,
                Wish::Middle => 0.5 * (from + to),
                Wish::At(at) => at,
            };
            places.sort_by(|p, q| (p - middle).abs().total_cmp(&(q - middle).abs()));
            for at in places {
                if matches!(wish, Wish::At(_)) && (at - middle).abs() > 0.9 {
                    break;
                }
                let hides = |(_, it): &&(usize, Opens)| high > it.up[0] + 0.05;
                let hidden = self.openings.iter().filter(|it| it.0 == side).filter(hides).any(|(_, it)| {
                    let middle = if side % 2 == 0 { it.at.x } else { it.at.y };
                    (middle - at).abs() < 0.5 * (it.wide + wide) + if it.is_way() { 0.05 } else { 0.2 }
                });
                let (own, clear) = (self.rect(side, at, wide, [0.0, deep]), self.rect(side, at, wide, [deep, deep + ahead]));
                let [x0, z0, x1, z1] = self.area;
                let inside = [own, clear].iter().all(|it| it[0] > x0 - 0.01 && it[1] > z0 - 0.01 && it[2] < x1 + 0.01 && it[3] < z1 + 0.01);
                let free = self.taken.iter().all(|it| apart(it, &own) && apart(it, &clear)) && self.kept.iter().all(|it| apart(it, &own));
                if !hidden && inside && free && self.leaves_ways(&own) {
                    self.taken.push(own);
                    self.kept.push(clear);
                    if high > 1.15 {
                        self.covered.push((side, [at - 0.5 * wide, at + 0.5 * wide]));
                    }
                    return Some(Spot { side, at });
                }
            }
        }
        None
    }

    /// Finds the free place that is the closest to the middle of the room for something so large, with some room all
    /// around it.
    fn in_the_middle(&mut self, size: Vec2, around: f32) -> Option<Vec2> {
        let [x0, z0, x1, z1] = self.area;
        let middle = 0.5 * vec2(x0 + x1, z0 + z1);
        let reach = 0.5 * (vec2(x1 - x0, z1 - z0) - size) - around;
        if reach.min_element() < 0.0 {
            return None;
        }
        let mut places: Vec<Vec2> = (-3..=3).flat_map(|x| (-3..=3).map(move |z| vec2(x as f32, z as f32) / 3.0)).collect();
        places.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        let around_it = |at: Vec2, more: f32| [at.x - 0.5 * size.x - more, at.y - 0.5 * size.y - more, at.x + 0.5 * size.x + more, at.y + 0.5 * size.y + more];
        let fits = |at: &Vec2| {
            let (own, wider) = (around_it(*at, 0.0), around_it(*at, around));
            self.taken.iter().all(|it| apart(it, &wider)) && self.kept.iter().all(|it| apart(it, &own)) && self.leaves_ways(&own)
        };
        let at = places.into_iter().map(|it| middle + it * reach).find(fits)?;
        self.taken.push(around_it(at, 0.0));
        Some(at)
    }

    /// Puts a thing of the library with its back to a wall.
    fn lean(&mut self, prop: Prop, sides: &[usize], wish: Wish, ahead: f32, dice: &mut Dice) -> Option<Spot> {
        self.lean_dyed(prop, sides, wish, ahead, dice, None)
    }

    fn lean_dyed(&mut self, prop: Prop, sides: &[usize], wish: Wish, ahead: f32, dice: &mut Dice, dye: Option<Dye>) -> Option<Spot> {
        let size = prop.size();
        let spot = self.find([size.x + 0.04, size.y, size.z + 0.04], sides, wish, ahead, dice)?;
        let open = self.light(self.place(spot, 0.5 * size.z), 0.6 * size.y);
        self.frame(spot).prop_there(prop, vec3(0.0, 0.0, -0.5 * size.z - 0.03), PI, open, dye);
        Some(spot)
    }

    /// Something small on what stands at a wall: so far to the right, up and from the wall.
    fn on(&mut self, spot: Spot, prop: Prop, place: Vec3, turn: f32) {
        let open = self.light(self.place(spot, -place.z), place.y + 0.1);
        self.frame(spot).prop_shaded(prop, place, PI + turn, open);
    }

    // The rooms.

    fn living(&mut self) {
        let mut dice = self.own(1);
        let rich = self.taste.rich;
        if self.taste.upstairs {
            self.door_to_the_stairs(&mut dice);
        }
        let sofa = dice.weigh(&[(Prop::Sofa, 1.6), (Prop::LeatherSofa, 0.6 + 1.6 * rich), (Prop::Bench, 1.0 - 0.9 * rich)]);
        let sides = self.sides(&mut dice);
        if let Some(spot) = self.lean(sofa, &sides, Wish::Middle, 0.35, &mut dice) {
            self.before_the_sofa(spot, sofa.size().z, &mut dice);
            // One looks from it to the television.
            let other = (spot.side + 2) % 4;
            if !self.television(&[other], Wish::At(spot.at), &mut dice) {
                self.television(&[(other + 1) % 4, (other + 3) % 4, other], Wish::Middle, &mut dice);
            }
            for _ in 0..if rich > 0.4 { 2 } else { 1 } {
                if dice.chance(0.65) {
                    let chair = if rich > 0.3 { Prop::Armchair } else { dice.pick(&[Prop::WoodChair, Prop::PlasticChair, Prop::Armchair]) };
                    self.lean(chair, &[(spot.side + 1) % 4, (spot.side + 3) % 4], Wish::Middle, 0.3, &mut dice);
                }
            }
        } else {
            self.television(&sides, Wish::Middle, &mut dice);
        }
        self.dining(&mut dice);
        let sides = self.sides(&mut dice);
        if dice.chance(0.8) {
            self.bookshelf(&sides, &mut dice);
        }
        if dice.chance(0.6) {
            self.cupboard(&sides, &mut dice);
        }
        if dice.chance(0.55) && let Some(spot) = self.lean(Prop::Drawers, &sides, Wish::Middle, 0.5, &mut dice) {
            self.on_the_drawers(spot, &mut dice);
        }
        self.breeze(&mut dice);
        self.more(&mut dice);
        for _ in 0..2 {
            let left = dice.pick(&[Prop::Suitcase, Prop::Ukulele, Prop::Rucksack, Prop::Boombox, Prop::Helmet]);
            self.lean(left, &sides, Wish::Corner, 0.0, &mut dice);
        }
    }

    /// In a large room there is space left for some more.
    fn more(&mut self, dice: &mut Dice) {
        let [x0, z0, x1, z1] = self.area;
        let taken: f32 = self.taken.iter().map(|it| (it[2] - it[0]) * (it[3] - it[1])).sum();
        let free = (x1 - x0) * (z1 - z0) - 2.6 * taken;
        for one in 0..(free / 6.0).clamp(0.0, 4.0) as usize {
            let sides = self.sides(dice);
            match (one + dice.below(2)) % 5 {
                0 => drop(self.lean(Prop::Bench, &sides, Wish::Middle, 0.4, dice)),
                1 => self.bookshelf(&sides, dice),
                2 => self.cupboard(&sides, dice),
                3 => drop(self.lean(Prop::Armchair, &sides, Wish::Corner, 0.4, dice)),
                _ => drop(self.lean(Prop::Drawers, &sides, Wish::Middle, 0.5, dice)),
            }
        }
    }

    /// Books and files on every second board.
    fn bookshelf(&mut self, sides: &[usize], dice: &mut Dice) {
        let Some(spot) = self.lean(Prop::Bookshelf, sides, Wish::Corner, 0.45, dice) else { return };
        let own = dice.fork(7);
        self.lit(spot, 0.3, 1.0, |kit| {
            for (index, (board, clear)) in [(0.375, 0.21), (0.635, 0.23), (0.915, 0.30)].into_iter().enumerate() {
                let (mut dice, goods) = (own.fork(index as u32), if index == 1 { Goods::Files } else { Goods::Books });
                let from = dice.range(-0.55, -0.3);
                kit.fill([from, dice.range(0.1, 0.55)], vec3(0.0, board, -0.46), [0.36, clear], goods, 0.75, &mut dice);
            }
        });
        self.on(spot, dice.pick(&[Prop::Vases, Prop::Boombox, Prop::Folders]), vec3(dice.range(-0.35, 0.35), Prop::Bookshelf.size().y, -0.3), 0.0);
    }

    /// Vases and jars on the open boards of a cupboard.
    fn cupboard(&mut self, sides: &[usize], dice: &mut Dice) {
        let Some(spot) = self.lean(Prop::Cupboard, sides, Wish::Corner, 0.5, dice) else { return };
        for y in [0.955, 1.295, 1.555] {
            if dice.chance(0.8) {
                let what = dice.pick(&[Prop::Vases, Prop::CrackerJar, Prop::PeanutJar, Prop::Lantern, Prop::Novels]);
                let deep = 0.5 * what.size().z;
                if what.size().y < 0.23 || y < 1.0 {
                    self.on(spot, what, vec3(dice.range(-0.16, 0.16), y, -0.05 - deep), dice.range(-0.3, 0.3));
                }
            }
        }
    }

    fn bedroom(&mut self) {
        let mut dice = self.own(2);
        let [x0, z0, x1, z1] = self.area;
        let large = (x1 - x0).min(z1 - z0) > 2.75 && (x1 - x0) * (z1 - z0) > 9.0;
        let sides = self.sides(&mut dice);
        let bed = if large { Prop::Bed } else { Prop::SingleBed };
        let wish = if large { Wish::Middle } else { Wish::Corner };
        let spot = self.lean(bed, &sides, wish, 0.4, &mut dice).map(|it| (it, bed)).or_else(|| Some((self.lean(Prop::SingleBed, &sides, Wish::Corner, 0.3, &mut dice)?, Prop::SingleBed)));
        if let Some((spot, bed)) = spot {
            for side in [-1.0, 1.0] {
                self.night_table(spot, side * (0.5 * bed.size().x + 0.29), &mut dice);
            }
            let mat = self.taste.cloth[1];
            let far = bed.size().z + 0.42;
            self.mat(self.place(spot, far), spot.side, vec2(1.5, 0.7), mat);
        }
        let sides = self.sides(&mut dice);
        self.lean(Prop::Wardrobe, &sides, Wish::Corner, 0.5, &mut dice);
        if dice.chance(0.6) && let Some(spot) = self.lean(Prop::Drawers, &sides, Wish::Middle, 0.5, &mut dice) {
            self.mirror(spot);
            self.on(spot, dice.pick(&[Prop::FoldedShirts, Prop::FoldedBatik, Prop::Novels]), vec3(-0.45, Prop::Drawers.size().y, -0.36), dice.range(-0.2, 0.2));
        }
        if dice.chance(0.5) {
            self.desk(&sides, &mut dice);
        }
        if large && dice.chance(0.5) {
            self.lean(Prop::Armchair, &sides, Wish::Corner, 0.35, &mut dice);
        }
        if dice.chance(0.5) {
            self.lean(Prop::Fan, &sides, Wish::Corner, 0.3, &mut dice);
        }
        self.lean(dice.pick(&[Prop::Suitcase, Prop::Ukulele, Prop::Rucksack]), &sides, Wish::Corner, 0.0, &mut dice);
    }

    fn kitchen(&mut self) {
        let mut dice = self.own(3);
        let sides = self.sides(&mut dice);
        self.worktop(&sides, &[3.0, 2.4, 1.9, 1.4], &mut dice);
        self.refrigerator(&sides, &mut dice);
        if dice.chance(0.6) {
            self.cupboard(&sides, &mut dice);
        }
        self.dining(&mut dice);
        self.stores(&sides, &mut dice);
    }

    fn everything(&mut self) {
        let mut dice = self.own(4);
        let sides = self.sides(&mut dice);
        self.lean(if dice.chance(0.5) { Prop::Bed } else { Prop::SingleBed }, &sides, Wish::Corner, 0.4, &mut dice);
        self.television(&sides, Wish::Middle, &mut dice);
        self.cupboard(&sides, &mut dice);
        if dice.chance(0.5) {
            self.worktop(&sides, &[1.4], &mut dice);
        }
        self.dining(&mut dice);
        self.lean(dice.pick(&[Prop::Armchair, Prop::WoodChair]), &sides, Wish::Middle, 0.3, &mut dice);
        self.breeze(&mut dice);
        self.stores(&sides, &mut dice);
    }

    fn bath(&mut self) {
        let mut dice = self.own(5);
        let sides = self.sides(&mut dice);
        let (white, tiles, rich) = (smooth([220, 219, 212], 190), self.taste.wall(Use::Bath), self.taste.rich > 0.35);
        self.switches();
        // A basin with water that one pours over oneself.
        let side = 0.78;
        if let Some(spot) = self.find([side, 0.7, side], &sides, Wish::Corner, 0.5, &mut dice) {
            let scoop = dice.pick(&[[206, 60, 70], [60, 120, 190], [70, 160, 90]]);
            self.lit(spot, 0.4, 0.8, |kit| {
                let half = 0.5 * side;
                kit.solid(vec3(-half, 0.0, -side), vec3(half, 0.7, 0.0), true);
                for [x0, z0, x1, z1] in [[-half, -side, half, 0.09 - side], [-half, -0.09, half, 0.0], [-half, 0.09 - side, 0.09 - half, -0.09], [half - 0.09, 0.09 - side, half, -0.09]] {
                    kit.block_shaded(vec3(x0, 0.0, z0), vec3(x1, 0.7, z1), tiles, [0.6, 0.95], true);
                }
                kit.level([0.09 - half, 0.09 - side, half - 0.09, -0.09], 0.58, 0.7, Paint::new(look::GLAZED, [70, 116, 122]).with([0, 0, 0]));
                bowl(&mut kit.at(vec3(0.1, 0.565, -0.36), 0.6), [0.07, 0.06], smooth(scoop, 140));
                tap(&mut kit.at(vec3(-0.12, 0.92, 0.0), 0.0));
            });
        }
        if let Some(spot) = self.find([0.44, 0.8, 0.68], &sides, Wish::Middle, 0.45, &mut dice) {
            self.lit(spot, 0.35, 0.6, |kit| if rich { toilet(kit, white) } else { squat(kit, white, tiles) });
        }
        if let Some(spot) = self.find([0.52, 0.85, 0.42], &sides, Wish::Middle, 0.5, &mut dice) {
            self.lit(spot, 0.3, 1.0, |kit| {
                kit.solid(vec3(-0.25, 0.0, -0.4), vec3(0.25, 0.85, 0.0), true);
                kit.block_shaded(vec3(-0.26, 0.70, -0.42), vec3(0.26, 0.84, 0.0), white, [0.6, 0.95], true);
                kit.level([-0.2, -0.36, 0.2, -0.08], 0.842, 0.55, white.shaded(0.72));
                kit.block_shaded(vec3(-0.08, 0.0, -0.26), vec3(0.08, 0.70, -0.08), white, [0.5, 0.7], false);
                tap(&mut kit.at(vec3(0.0, 0.95, 0.0), 0.0));
            });
            self.mirror(spot);
        }
        if (rich || dice.chance(0.3)) && let Some(spot) = self.find([0.62, 0.88, 0.6], &sides, Wish::Corner, 0.5, &mut dice) {
            self.lit(spot, 0.3, 0.8, washing_machine);
            self.on(spot, Prop::Detergent, vec3(0.14, 0.86, -0.2), 0.0);
        }
        if let Some(spot) = self.bare_wall(0.62, &mut dice) {
            let cloth = Paint::new(look::CLOTH, self.taste.cloth[1]);
            self.lit(spot, 0.1, 1.2, |kit| {
                let mut kit = kit.little();
                kit.tube(&[vec3(-0.3, 1.45, -0.06), vec3(0.3, 1.45, -0.06)], &[0.009], 6, STEEL);
                folds(&mut kit, [-0.2, 0.18], [0.75, 1.46], -0.075, cloth);
            });
        }
    }

    // What is in them.

    /// A door that is shut.
    fn door_to_the_stairs(&mut self, dice: &mut Dice) {
        let (wide, high) = (0.84, 2.06);
        let sides = self.sides(dice);
        let Some(spot) = self.find([wide + 0.14, high + 0.07, 0.03], &sides, Wish::Corner, 0.75, dice) else { return };
        let (frame, wood) = (Paint { look: look::PAINT, extra: [70, 0, 0], ..self.taste.frame }, Paint::new(look::JOINERY, self.taste.wood.colour).aged(0.2));
        self.lit(spot, 0.2, 1.4, |kit| {
            for x in [-0.5 * wide - 0.035, 0.5 * wide + 0.035] {
                kit.block_shaded(vec3(x - 0.035, 0.0, -0.045), vec3(x + 0.035, high, 0.0), frame, [0.7, 0.9], false);
            }
            kit.block_shaded(vec3(-0.5 * wide - 0.07, high, -0.045), vec3(0.5 * wide + 0.07, high + 0.07, 0.0), frame, [0.8, 0.9], true);
            kit.at(vec3(-0.5 * wide, 0.008, -0.012), 0.0).door_leaf([wide, high - 0.01], wood);
        });
    }

    /// A mat with a low table on it.
    fn before_the_sofa(&mut self, spot: Spot, deep: f32, dice: &mut Dice) {
        let (_, across) = self.along(spot.side);
        if across < deep + 1.9 {
            return;
        }
        let middle = self.place(spot, deep + 0.72);
        let cloth = self.taste.cloth[1];
        self.mat(middle, spot.side, vec2(1.9, 1.25), cloth);
        let size = vec2(dice.range(0.85, 1.1), 0.5);
        let own = self.rect(spot.side, spot.at, size.x, [deep + 0.47, deep + 0.47 + size.y]);
        if !self.taken.iter().chain(&self.kept).all(|it| apart(it, &own)) || !self.leaves_ways(&own) {
            return;
        }
        self.taken.push(own);
        let (wood, magazine) = (self.taste.wood, dice.chance(0.6));
        let turn = dice.range(-0.3, 0.3);
        self.lit(spot, deep + 0.72, 0.4, |kit| {
            let mut kit = kit.at(vec3(0.0, 0.0, -deep - 0.72), 0.0);
            table(&mut kit, size, 0.42, 0.035, wood);
            if magazine {
                kit.prop_shaded(Prop::Novels, vec3(-0.2, 0.42, 0.02), turn, 0.95);
            }
        });
        let open = self.light(middle, 0.5);
        let side = spot.side;
        let mut kit = self.kit.at(vec3(middle.x, 0.0, middle.y), TURNS[side]);
        kit.prop_shaded(dice.pick(&[Prop::Thermos, Prop::PeanutJar, Prop::CrackerJar]), vec3(0.26, 0.42, 0.0), PI, open);
    }

    /// A thin mat on the floor, around that place. It is wide along the side of the room that it belongs to.
    fn mat(&mut self, middle: Vec2, side: usize, size: Vec2, colour: [u8; 3]) {
        let ([x0, z0, x1, z1], open) = (self.area, self.light(middle, 0.0));
        let half = 0.5 * if side.is_multiple_of(2) { size } else { size.perp().abs() };
        let (low, high) = ((middle - half).max(vec2(x0, z0) + 0.05), (middle + half).min(vec2(x1, z1) - 0.05));
        if (high - low).min_element() < 0.4 {
            return;
        }
        let (paint, rim) = (Paint::new(look::CLOTH, colour).aged(0.3), Paint::new(look::CLOTH, colour).shaded(0.62).aged(0.3));
        let mut kit = self.kit.little();
        kit.block_shaded(vec3(low.x, 0.0, low.y), vec3(high.x, 0.010, high.y), rim, [0.8 * open, 0.9 * open], false);
        kit.level([low.x + 0.07, low.y + 0.07, high.x - 0.07, high.y - 0.07], 0.0125, 0.9 * open, paint);
    }

    /// A television on a low board, or an old one on a chest of drawers.
    fn television(&mut self, sides: &[usize], wish: Wish, dice: &mut Dice) -> bool {
        if self.taste.rich < 0.25 && dice.chance(0.6) {
            let Some(spot) = self.lean(Prop::Drawers, sides, wish, 0.7, dice) else { return false };
            let old = dice.pick(&[Prop::OldTelevision, Prop::Television]);
            self.on(spot, old, vec3(0.1, Prop::Drawers.size().y, -0.42), 0.0);
            return true;
        }
        let (long, wood) = (dice.pick(&[1.6, 1.4, 1.8]), self.taste.wood);
        let Some(spot) = self.find([long, 1.2, 0.44], sides, wish, 0.7, dice) else { return false };
        let wide = long - dice.range(0.35, 0.6);
        self.lit(spot, 0.3, 0.5, |kit| {
            // Two drawers and a gap between them for whatever has a plug.
            kit.solid(vec3(-0.5 * long, 0.0, -0.42), vec3(0.5 * long, 0.46, 0.0), true);
            kit.block_shaded(vec3(-0.5 * long, 0.42, -0.42), vec3(0.5 * long, 0.46, -0.01), wood, [0.8, 0.95], true);
            for side in [-1.0, 1.0f32] {
                let (a, b) = (side * 0.5 * long, side * 0.17 * long);
                kit.block_shaded(vec3(a.min(b), 0.08, -0.40), vec3(a.max(b), 0.42, -0.01), wood.shaded(0.9), [0.55, 0.8], true);
                kit.little().block_shaded(vec3(0.5 * (a + b) - 0.06, 0.245, -0.415), vec3(0.5 * (a + b) + 0.06, 0.26, -0.40), STEEL, [0.8, 0.9], true);
                kit.block_shaded(vec3(side * 0.46 * long - 0.02, 0.0, -0.36), vec3(side * 0.46 * long + 0.02, 0.08, -0.05), DARK, [0.4, 0.5], false);
            }
            kit.block_shaded(vec3(-0.17 * long, 0.08, -0.38), vec3(0.17 * long, 0.11, -0.01), wood.shaded(0.8), [0.5, 0.6], true);
            kit.upright(vec2(-0.17 * long, -0.012), vec2(0.17 * long, -0.012), 0.1, 0.42, [0.25, 0.35], wood.shaded(0.6));
            screen(&mut kit.at(vec3(0.0, 0.46, -0.2), 0.0), wide);
        });
        self.on(spot, Prop::CassettePlayer, vec3(0.0, 0.11, -0.2), 0.0);
        true
    }

    /// Where one eats, if there is room for that in the middle.
    fn dining(&mut self, dice: &mut Dice) {
        let chair = if self.taste.rich < 0.3 { dice.pick(&[Prop::PlasticChair, Prop::WoodChair, Prop::Stool]) } else { Prop::WoodChair };
        // Four chairs around a table, or two in a small room.
        let across = dice.chance(0.5);
        for (size, count) in [(Vec2::splat(2.1), 4), (if across { vec2(2.1, 1.1) } else { vec2(1.1, 2.1) }, 2)] {
            let Some(at) = self.in_the_middle(size, 0.4) else { continue };
            let first = if count == 4 { dice.range(0.0, TAU) } else if across { FRAC_PI_2 } else { 0.0 };
            let open = self.light(at, 0.8);
            let mut kit = self.kit.at(vec3(at.x, 0.0, at.y), first);
            kit.prop_shaded(Prop::RoundTable, Vec3::ZERO, 0.0, open);
            for one in 0..count {
                let mut kit = kit.at(Vec3::ZERO, TAU * one as f32 / count as f32);
                kit.prop_shaded(chair, vec3(0.0, 0.0, -0.66 - 0.2 * chair.size().z), dice.range(-0.2, 0.2), open);
            }
            let top = Prop::RoundTable.size().y;
            let things = [Prop::Oranges, Prop::Thermos, Prop::Vases, Prop::PeanutJar];
            let (one, other) = (dice.below(4), 1 + dice.below(3));
            if things[one] != Prop::Oranges {
                kit.prop_shaded(things[one], vec3(0.05, top, 0.1), dice.range(-0.5, 0.5), open);
            }
            if things[(one + other) % 4] != Prop::Oranges {
                kit.prop_shaded(things[(one + other) % 4], vec3(-0.2, top, -0.15), dice.range(-0.5, 0.5), open);
            }
            return;
        }
    }

    fn on_the_drawers(&mut self, spot: Spot, dice: &mut Dice) {
        let (top, things) = (Prop::Drawers.size().y, [Prop::Boombox, Prop::Vases, Prop::Books, Prop::Lantern, Prop::AlarmClock, Prop::Laptop]);
        let first = dice.below(things.len());
        for (one, x) in [-0.44, 0.02, 0.46].into_iter().enumerate() {
            if dice.chance(0.75) {
                self.on(spot, things[(first + one) % things.len()], vec3(x, top, -0.4), dice.range(-0.25, 0.25));
            }
        }
    }

    /// A fan on the floor or below the ceiling.
    fn breeze(&mut self, dice: &mut Dice) {
        let [x0, z0, x1, z1] = self.area;
        if self.high > 2.75 && (x1 - x0).min(z1 - z0) > 2.8 && dice.chance(0.5) {
            let at = vec2(0.5 * (x0 + x1), 0.5 * (z0 + z1)) + 0.22 * vec2(x1 - x0, z1 - z0);
            let open = self.light(at, self.high - 0.4);
            self.kit.prop_shaded(Prop::CeilingFan, vec3(at.x, self.high - Prop::CeilingFan.size().y, at.y), 0.4, open);
        } else {
            let sides = self.sides(dice);
            self.lean(Prop::Fan, &sides, Wish::Corner, 0.3, dice);
        }
    }

    /// A small chest beside a bed, so far to the side of its middle, with a clock or a book on it.
    fn night_table(&mut self, bed: Spot, aside: f32, dice: &mut Dice) {
        // In the frame of a side x runs along it one way, and as x or z of the room it may run the other way.
        let Some(spot) = self.find([0.44, 0.5, 0.4], &[bed.side], Wish::At(bed.at + aside), 0.0, dice).filter(|it| (it.at - bed.at - aside).abs() < 0.3) else { return };
        let wood = self.taste.wood;
        self.lit(spot, 0.2, 0.4, |kit| {
            kit.solid(vec3(-0.2, 0.0, -0.38), vec3(0.2, 0.5, 0.0), true);
            kit.block_shaded(vec3(-0.21, 0.47, -0.39), vec3(0.21, 0.5, -0.01), wood, [0.8, 0.95], true);
            kit.block_shaded(vec3(-0.19, 0.1, -0.37), vec3(0.19, 0.47, -0.01), wood.shaded(0.9), [0.5, 0.75], true);
            let mut kit = kit.little();
            for y in [0.2, 0.37] {
                kit.block_shaded(vec3(-0.17, y - 0.075, -0.38), vec3(0.17, y + 0.075, -0.37), wood, [0.6, 0.75], true);
                kit.block_shaded(vec3(-0.03, y - 0.008, -0.395), vec3(0.03, y + 0.008, -0.38), STEEL, [0.8, 0.9], true);
            }
            for x in [-0.17, 0.17] {
                kit.block_shaded(vec3(x - 0.015, 0.0, -0.35), vec3(x + 0.015, 0.1, -0.05), wood.shaded(0.7), [0.4, 0.5], false);
            }
        });
        if dice.chance(0.8) {
            self.on(spot, dice.pick(&[Prop::AlarmClock, Prop::Novels, Prop::Lantern]), vec3(0.02, 0.5, -0.2), dice.range(-0.3, 0.3));
        }
    }

    fn desk(&mut self, sides: &[usize], dice: &mut Dice) {
        // With the chair before it.
        let Some(spot) = self.find([1.1, 0.76, 1.08], sides, Wish::Corner, 0.2, dice) else { return };
        let wood = self.taste.wood;
        self.lit(spot, 0.3, 0.8, |kit| table(&mut kit.at(vec3(0.0, 0.0, -0.285), 0.0), vec2(1.08, 0.53), 0.75, 0.03, wood));
        self.on(spot, Prop::Laptop, vec3(0.06, 0.75, -0.28), dice.range(-0.15, 0.15));
        self.on(spot, Prop::Books, vec3(-0.34, 0.75, -0.2), dice.range(-0.1, 0.1));
        let (at, open) = (vec3(0.05, 0.0, -0.78), self.light(self.place(spot, 0.8), 0.6));
        let turn = dice.range(-0.35, 0.35);
        self.frame(spot).prop_shaded(Prop::WoodChair, at, turn, open);
        self.taken.push(self.rect(spot.side, spot.at, 0.55, [0.55, 1.08]));
    }

    /// Where one cooks: tiles, a stove with a bottle of gas below it, and a sink, as long as there is room for it.
    fn worktop(&mut self, sides: &[usize], longs: &[f32], dice: &mut Dice) {
        let deep = 0.58;
        let Some((long, spot)) = longs.iter().find_map(|&long| Some((long, self.find([long, 0.86, deep], sides, Wish::Middle, 0.7, dice)?))) else { return };
        let (half, high) = (0.5 * long, 0.84);
        let tiles = Paint::new(look::FLOOR, dice.pick(&[[198, 197, 189], [156, 180, 182], [188, 170, 140]])).aged(0.2).with([floor::CERAMIC + floor::LINES, 0, 0]);
        let top = dice.pick(&[smooth([58, 58, 60], 170), smooth([206, 200, 188], 140), smooth([120, 116, 110], 150)]);
        let (doors, curtain) = (self.taste.wood, dice.chance(1.0 - self.taste.rich));
        let cloth = Paint::new(look::CLOTH, self.taste.cloth[0]);
        let goods = dice.fork(1);
        self.lit(spot, 0.3, 0.9, |kit| {
            kit.solid(vec3(-half, 0.0, -deep), vec3(half, high, 0.0), true);
            kit.block_shaded(vec3(-half - 0.01, high - 0.05, -deep - 0.02), vec3(half + 0.01, high, 0.0), top, [0.8, 1.0], true);
            // Walls of tiles carry it, and between them it is closed by doors or by a piece of cloth.
            let parts = (long / 0.75).round().max(1.0) as usize;
            for part in 0..=parts {
                let x = -half + (long - 0.08) * part as f32 / parts as f32;
                kit.block_shaded(vec3(x, 0.0, -deep), vec3(x + 0.08, high - 0.05, -0.01), tiles, [0.6, 0.85], false);
            }
            for part in 0..parts {
                let (a, b) = (-half + 0.08 + (long - 0.08) * part as f32 / parts as f32, -half + (long - 0.08) * (part + 1) as f32 / parts as f32);
                if curtain {
                    folds(&mut kit.little(), [a, b], [0.05, high - 0.06], -deep + 0.05, cloth);
                } else {
                    kit.block_shaded(vec3(a, 0.08, -deep + 0.02), vec3(b, high - 0.06, -deep + 0.045), doors, [0.55, 0.85], true);
                    kit.little().block_shaded(vec3(b - 0.08, 0.5, -deep), vec3(b - 0.06, 0.64, -deep + 0.02), STEEL, [0.8, 0.9], true);
                }
            }
            // Tiles behind it keep fat off the wall.
            kit.little().upright(vec2(-half, -0.008), vec2(half, -0.008), high, high + 0.45, [0.85, 0.95], tiles);
            sink(&mut kit.at(vec3(half - 0.42, high, -0.3), 0.0));
            // A board with spices above it.
            if long > 1.8 {
                let mut kit = kit.little();
                kit.block_shaded(vec3(-half + 0.1, high + 0.62, -0.2), vec3(-half + 1.1, high + 0.645, 0.0), doors, [0.8, 0.95], true);
                kit.fill([-half + 0.14, -half + 1.06], vec3(0.0, high + 0.647, -0.17), [0.14, 0.24], Goods::Kitchen, 0.9, &mut goods.fork(1));
            }
        });
        for (prop, x, z) in [(Prop::Stove, 0.42 - half, -0.3), (Prop::RiceCooker, 1.0 - half, -0.28), (Prop::EnamelPot, 1.36 - half, -0.26), (Prop::Thermos, 1.62 - half, -0.18)] {
            if x + 0.2 < half - 0.7 || prop == Prop::Stove {
                self.on(spot, prop, vec3(x, high, z), 0.0);
            }
        }
        self.on(spot, Prop::Wok, vec3(0.32 - half, high + 0.115, -0.3), 0.3);
    }

    /// White or grey, with a small door above a large one.
    fn refrigerator(&mut self, sides: &[usize], dice: &mut Dice) {
        let (wide, high) = (0.56, dice.range(1.4, 1.68));
        let Some(spot) = self.find([wide + 0.06, high, 0.64], sides, Wish::Corner, 0.6, dice) else { return };
        let paint = dice.pick(&[smooth([226, 228, 226], 120), smooth([176, 180, 184], 160), smooth([150, 40, 44], 150), smooth([198, 208, 214], 130)]);
        self.lit(spot, 0.4, 1.0, |kit| {
            let half = 0.5 * wide;
            kit.solid(vec3(-half, 0.0, -0.62), vec3(half, high, -0.02), true);
            kit.block_shaded(vec3(-half, 0.04, -0.56), vec3(half, high, -0.02), paint.shaded(0.9), [0.5, 0.95], true);
            kit.block_shaded(vec3(-half + 0.03, 0.0, -0.5), vec3(half - 0.03, 0.04, -0.06), DARK, [0.3, 0.3], false);
            let cut = high - 0.44;
            for (low, top, handle) in [(0.05, cut - 0.006, [cut - 0.42, cut - 0.06]), (cut + 0.006, high - 0.004, [cut + 0.05, cut + 0.22])] {
                kit.block_shaded(vec3(-half, low, -0.62), vec3(half, top, -0.565), paint, [0.6, 0.95], true);
                kit.little().block_shaded(vec3(half - 0.07, handle[0], -0.65), vec3(half - 0.045, handle[1], -0.62), STEEL, [0.8, 0.9], true);
            }
        });
        if dice.chance(0.5) {
            self.on(spot, Prop::RiceCooker, vec3(0.0, high, -0.3), 0.2);
        }
    }

    /// Water, gas and rice on the floor.
    fn stores(&mut self, sides: &[usize], dice: &mut Dice) {
        for prop in [Prop::Gallon, Prop::GasTank, Prop::Gallon, Prop::RiceSack] {
            if dice.chance(0.7) {
                self.lean(prop, sides, Wish::Corner, 0.0, dice);
            }
        }
    }

    /// Pictures, a clock, a calendar and a shrine wherever a wall is bare, curtains, and a switch beside each door.
    fn on_the_walls(&mut self, of: Use) {
        let mut dice = self.own(9);
        self.curtains(of, &mut dice);
        self.switches();
        let count = match of {
            Use::Living | Use::Everything => 4,
            Use::Bedroom => 2,
            Use::Kitchen | Use::Bath => 1,
        };
        for one in 0..count {
            let wide = dice.range(0.45, 0.85);
            let Some(spot) = self.bare_wall(wide + 0.1, &mut dice) else { return };
            let (kind, frame) = ((one + dice.below(2)) % 4, if dice.chance(0.6) { self.taste.wood } else { DARK });
            let (cloth, tall) = (self.taste.cloth, wide * dice.pick(&[0.72, 1.0, 1.3]));
            self.lit(spot, 0.05, 1.6, |kit| {
                let mut kit = kit.little();
                match kind {
                    0 => clock(&mut kit.at(vec3(0.0, 1.85, 0.0), 0.0)),
                    1 => calendar(&mut kit.at(vec3(0.0, 1.55, 0.0), 0.0)),
                    _ => picture(&mut kit.at(vec3(0.0, 1.55, 0.0), 0.0), vec2(wide, tall.min(0.9)), frame, cloth),
                }
            });
        }
        // Where the gods get their offerings every day: high up in a corner.
        if of != Use::Kitchen && dice.chance(0.7) {
            let Some(spot) = self.bare_wall(0.42, &mut dice) else { return };
            let wood = self.taste.wood;
            self.lit(spot, 0.15, 2.0, |kit| altar(&mut kit.at(Vec3::Y * 1.92, 0.0), wood));
            self.on(spot, Prop::Canang, vec3(0.0, 1.945, -0.13), 0.0);
        }
    }

    /// Finds a stretch of wall so wide that nothing covers, and covers it.
    fn bare_wall(&mut self, wide: f32, dice: &mut Dice) -> Option<Spot> {
        for side in self.sides(dice) {
            let ([from, to], _) = self.along(side);
            let steps = ((to - from - wide - 0.2) / 0.15).max(-1.0) as i32;
            let start = dice.below(steps.max(0) as usize + 1) as i32;
            for step in 0..=steps {
                let at = from + 0.1 + 0.5 * wide + 0.15 * ((start + step) % (steps + 1)) as f32;
                let [a, b] = [at - 0.5 * wide, at + 0.5 * wide];
                if self.covered.iter().all(|(other, it)| *other != side || it[1] < a || it[0] > b) {
                    self.covered.push((side, [a, b]));
                    return Some(Spot { side, at });
                }
            }
        }
        None
    }

    /// Drawn to both sides of each window to the outside.
    fn curtains(&mut self, of: Use, dice: &mut Dice) {
        let share = if of == Use::Kitchen { 0.35 } else { 0.85 };
        let (rod, cloth) = (dice.pick(&[STEEL, smooth([150, 116, 66], 150), WHITE]), Paint::new(look::CLOTH, self.taste.cloth[0]));
        let long = dice.chance(0.5);
        for (side, it) in self.openings.clone() {
            if !matches!(it.fill, Fill::Window { .. }) || !dice.chance(share) {
                continue;
            }
            let at = if side % 2 == 0 { it.at.x } else { it.at.y };
            let (half, top) = (0.5 * it.wide + 0.14, (it.up[1] + 0.12).min(self.high - 0.1));
            let foot = if long && of != Use::Kitchen { 0.06 } else { it.up[0] - 0.18 };
            let gathered = half * dice.range(0.24, 0.42);
            // It hangs before the window, so it gets less light than that.
            self.lit(Spot { side, at }, 0.3, 1.3, |kit| {
                let mut kit = kit.little();
                kit.tube(&[vec3(-half - 0.06, top, -0.09), vec3(half + 0.06, top, -0.09)], &[0.011], 6, rod);
                for end in [-half - 0.06, half + 0.06] {
                    kit.beam(vec3(end * 0.97, top, -0.09), vec3(end * 0.97, top, 0.0), 0.012, 0.012, rod);
                    kit.block_shaded(vec3(end - 0.012, top - 0.018, -0.108), vec3(end + 0.012, top + 0.018, -0.072), rod, [0.8, 0.95], true);
                }
                for side in [-1.0, 1.0f32] {
                    let (a, b) = (side * half, side * (half - gathered));
                    folds(&mut kit, [a.min(b), a.max(b)], [foot, top + 0.02], -0.09, cloth);
                }
            });
        }
    }

    /// A switch on the wall beside each door, and a socket below it.
    fn switches(&mut self) {
        for (side, it) in self.openings.clone().into_iter().filter(|it| it.1.is_way()) {
            let ([from, to], _) = self.along(side);
            let middle = if side % 2 == 0 { it.at.x } else { it.at.y };
            let beside = [middle - 0.5 * it.wide - 0.2, middle + 0.5 * it.wide + 0.2].into_iter().find(|at| (from + 0.1..to - 0.1).contains(at));
            if let Some(at) = beside {
                self.lit(Spot { side, at }, 0.05, 1.3, |kit| {
                    let mut kit = kit.little();
                    kit.block_shaded(vec3(-0.04, 1.2, -0.012), vec3(0.04, 1.28, 0.0), WHITE, [0.85, 0.95], true);
                    kit.block_shaded(vec3(-0.018, 1.215, -0.017), vec3(0.018, 1.265, -0.012), WHITE.shaded(0.94), [0.85, 0.95], true);
                });
            }
        }
    }

    /// One above what stands there, unless there is a window.
    fn mirror(&mut self, spot: Spot) {
        let (wood, reach) = (self.taste.wood, [spot.at - 0.45, spot.at + 0.45]);
        if self.covered.iter().any(|(side, it)| *side == spot.side && it[1] > reach[0] && it[0] < reach[1]) {
            return;
        }
        self.covered.push((spot.side, reach));
        self.lit(spot, 0.05, 1.4, |kit| {
            let mut kit = kit.little();
            kit.block_shaded(vec3(-0.38, 0.98, -0.03), vec3(0.38, 1.82, 0.0), wood, [0.8, 0.9], true);
            kit.upright(vec2(-0.33, -0.032), vec2(0.33, -0.032), 1.03, 1.77, [0.8, 1.0], smooth([170, 182, 188], 250));
        });
    }
}

/// A table on four legs around the origin.
fn table(kit: &mut Kit<'_>, size: Vec2, high: f32, thick: f32, wood: Paint) {
    let half = 0.5 * size;
    kit.solid(vec3(-half.x, 0.0, -half.y), vec3(half.x, high, half.y), true);
    kit.block_shaded(vec3(-half.x, high - thick, -half.y), vec3(half.x, high, half.y), wood, [0.75, 0.95], true);
    kit.block_shaded(vec3(-half.x + 0.05, high - thick - 0.07, -half.y + 0.05), vec3(half.x - 0.05, high - thick, half.y - 0.05), wood.shaded(0.85), [0.5, 0.6], true);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        kit.stave(vec3(x * (half.x - 0.055), 0.0, z * (half.y - 0.055)), vec3(0.05, high - thick, 0.05), wood.shaded(0.8));
    }
}

/// A flat screen so wide on two feet, whose lower edge is a little above the origin. It is off.
fn screen(kit: &mut Kit<'_>, wide: f32) {
    let (half, tall) = (0.5 * wide, 0.565 * wide);
    let mut kit = kit.little();
    kit.block_shaded(vec3(-half, 0.05, -0.012), vec3(half, 0.05 + tall, 0.022), DARK, [0.8, 0.95], true);
    kit.block_shaded(vec3(-0.6 * half, 0.1, 0.022), vec3(0.6 * half, 0.05 + 0.6 * tall, 0.05), DARK, [0.6, 0.7], true);
    kit.upright(vec2(0.008 - half, -0.0135), vec2(half - 0.008, -0.0135), 0.07, 0.042 + tall, [0.8, 1.0], smooth([12, 13, 16], 236));
    for x in [-0.7 * half, 0.7 * half] {
        kit.beam(vec3(x, 0.05, 0.0), vec3(x, 0.004, -0.09), 0.016, 0.012, DARK);
        kit.beam(vec3(x, 0.05, 0.0), vec3(x, 0.004, 0.09), 0.016, 0.012, DARK);
    }
}

/// A basin of steel in a worktop, with its tap. The origin is in its middle, at the height of the top.
fn sink(kit: &mut Kit<'_>) {
    let mut kit = kit.little();
    let (x, z) = (0.23, 0.18);
    // Its rim lies on the top, and what is below that is only dark enough to look deep.
    kit.block_shaded(vec3(-x - 0.03, 0.0, -z - 0.03), vec3(x + 0.03, 0.006, z + 0.03), STEEL, [0.8, 0.95], true);
    kit.level([-x, -z, x, z], 0.0075, 0.45, STEEL.shaded(0.5));
    kit.level([-x + 0.05, -z + 0.05, x - 0.05, z - 0.05], 0.009, 0.6, STEEL.shaded(0.62));
    let tap = [vec3(0.0, 0.0, z + 0.05), vec3(0.0, 0.2, z + 0.05), vec3(0.0, 0.24, z), vec3(0.0, 0.235, z - 0.07), vec3(0.0, 0.2, z - 0.09)];
    kit.tube(&tap, &[0.011], 8, STEEL);
}

/// A tap on a wall, whose pipe comes out of it at the origin.
fn tap(kit: &mut Kit<'_>) {
    kit.little().tube(&[Vec3::ZERO, vec3(0.0, 0.0, -0.1), vec3(0.0, -0.05, -0.12)], &[0.011], 6, STEEL);
    kit.little().block_shaded(vec3(-0.03, 0.012, -0.06), vec3(0.03, 0.026, -0.04), STEEL, [0.8, 0.95], true);
}

/// Something round and hollow of thin plastic, so wide and so high.
fn bowl(kit: &mut Kit<'_>, [radius, high]: [f32; 2], paint: Paint) {
    let mut kit = kit.little();
    let sides = kit.round(12);
    kit.lathe(Vec3::ZERO, &[(0.0, 0.004), (0.8 * radius, 0.004), (radius, high), (radius - 0.004, high), (0.78 * radius, 0.01), (0.0, 0.01)], sides, paint);
}

/// One to sit on, with its back to the wall.
fn toilet(kit: &mut Kit<'_>, white: Paint) {
    kit.solid(vec3(-0.2, 0.0, -0.66), vec3(0.2, 0.42, 0.0), true);
    let sides = kit.round(20);
    kit.block_shaded(vec3(-0.2, 0.4, -0.19), vec3(0.2, 0.74, -0.01), white, [0.7, 0.95], true);
    kit.block_shaded(vec3(-0.21, 0.74, -0.2), vec3(0.21, 0.775, 0.0), white, [0.85, 0.95], true);
    kit.block_shaded(vec3(-0.11, 0.0, -0.45), vec3(0.11, 0.36, -0.05), white, [0.45, 0.7], false);
    let mut kit = kit.at(vec3(0.0, 0.0, -0.42), 0.0);
    kit.lathe(Vec3::ZERO, &[(0.10, 0.0), (0.115, 0.12), (0.17, 0.30), (0.195, 0.385)], sides, white);
    kit.lathe(Vec3::Y * 0.385, &[(0.205, 0.0), (0.205, 0.022), (0.19, 0.034), (0.0, 0.036)], sides, white);
}

/// One to squat over, on a low step of tiles.
fn squat(kit: &mut Kit<'_>, white: Paint, tiles: Paint) {
    kit.solid(vec3(-0.34, 0.0, -0.66), vec3(0.34, 0.16, 0.0), true);
    kit.block_shaded(vec3(-0.34, 0.0, -0.68), vec3(0.34, 0.15, 0.0), tiles, [0.6, 0.85], true);
    let mut kit = kit.little();
    kit.block_shaded(vec3(-0.2, 0.15, -0.62), vec3(0.2, 0.175, -0.1), white, [0.8, 0.95], true);
    kit.level([-0.075, -0.52, 0.075, -0.2], 0.1765, 0.4, white.shaded(0.35));
    for x in [-0.14, 0.14] {
        for rib in 0..5 {
            let z = -0.46 + 0.045 * rib as f32;
            kit.block_shaded(vec3(x - 0.045, 0.175, z), vec3(x + 0.045, 0.182, z + 0.025), white, [0.7, 0.95], true);
        }
    }
    bowl(&mut kit.at(vec3(0.27, 0.15, -0.14), 0.0), [0.1, 0.2], smooth([64, 110, 170], 130));
}

fn washing_machine(kit: &mut Kit<'_>) {
    kit.solid(vec3(-0.3, 0.0, -0.58), vec3(0.3, 0.86, 0.0), true);
    kit.block_shaded(vec3(-0.29, 0.02, -0.56), vec3(0.29, 0.86, -0.01), WHITE, [0.55, 0.95], true);
    let mut kit = kit.little();
    masks::disc(&mut kit, vec2(0.0, 0.42), Vec2::splat(0.18), [-0.585, -0.56], [STEEL, STEEL]);
    masks::disc(&mut kit, vec2(0.0, 0.42), Vec2::splat(0.145), [-0.59, -0.585], [smooth([26, 30, 36], 230), DARK]);
    kit.block_shaded(vec3(-0.27, 0.74, -0.566), vec3(0.27, 0.83, -0.56), smooth([206, 210, 212], 110), [0.8, 0.9], true);
    masks::disc(&mut kit, vec2(0.12, 0.785), Vec2::splat(0.028), [-0.585, -0.566], [STEEL, STEEL]);
}

/// A piece of cloth that hangs in folds, from there to there along x and between two heights.
pub(crate) fn folds(kit: &mut Kit<'_>, [from, to]: [f32; 2], [low, high]: [f32; 2], z: f32, cloth: Paint) {
    let count = ((to - from) / 0.075).round().max(2.0);
    let at = |u: f32, v: f32| {
        let swing = (TAU * count * u).sin() * (0.018 + 0.012 * v) + 0.006 * (TAU * (count * 0.37 * u + 0.2)).sin();
        vec3(from + (to - from) * u, high + (low - high) * v, z + swing)
    };
    kit.surface([count as usize * 4, 1], vec2(2.2 * (to - from), high - low), &at, &|_| Vec3::NEG_Z, 0.85, cloth);
}

/// A clock around the origin, at ten past ten.
fn clock(kit: &mut Kit<'_>) {
    masks::disc(kit, Vec2::ZERO, Vec2::splat(0.15), [-0.035, 0.0], [DARK, DARK]);
    masks::disc(kit, Vec2::ZERO, Vec2::splat(0.135), [-0.037, -0.035], [WHITE, WHITE]);
    for hour in 0..12 {
        let way = Vec2::from_angle(TAU * hour as f32 / 12.0);
        let (a, b) = (0.112 * way, 0.126 * way);
        kit.beam(a.extend(-0.038), b.extend(-0.038), 0.006, 0.002, DARK);
    }
    for (angle, long, wide) in [(2.62, 0.07, 0.009), (0.52, 0.1, 0.006)] {
        kit.beam(vec3(0.0, 0.0, -0.040), (long * Vec2::from_angle(angle)).extend(-0.040), wide, 0.002, DARK);
    }
}

/// A calendar of the kind that shops give away: a picture, and below it the days of a month.
fn calendar(kit: &mut Kit<'_>) {
    let paper = smooth([238, 236, 228], 20);
    kit.block_shaded(vec3(-0.17, -0.27, -0.006), vec3(0.17, 0.27, 0.0), paper, [0.85, 0.95], true);
    // The hills are printed on the sky.
    let mut field = |[x0, y0, x1, y1]: Rect, colour: [u8; 3]| {
        let z = if y1 == 0.12 { -0.009 } else { -0.0075 };
        kit.upright(vec2(x0, z), vec2(x1, z), y0, y1, [0.85, 0.95], smooth(colour, 30));
    };
    field([-0.155, 0.05, 0.155, 0.255], [86, 138, 150]);
    field([-0.155, 0.05, 0.155, 0.12], [70, 110, 62]);
    field([-0.155, 0.005, 0.155, 0.04], [178, 36, 34]);
    for (row, column) in (0..5).flat_map(|row| (0..7).map(move |column| (row, column))) {
        let (x, y) = (-0.132 + 0.044 * column as f32, -0.03 - 0.045 * row as f32);
        field([x - 0.008, y - 0.011, x + 0.008, y + 0.011], if column == 0 { [190, 40, 38] } else { [52, 52, 56] });
    }
}

/// A picture in a frame: hills behind rice fields, in the colours of the cloth in that home.
fn picture(kit: &mut Kit<'_>, size: Vec2, frame: Paint, cloth: [[u8; 3]; 2]) {
    let half = 0.5 * size;
    kit.block_shaded(vec3(-half.x, -half.y, -0.028), vec3(half.x, half.y, 0.0), frame, [0.8, 0.95], true);
    let (x, y) = (half.x - 0.03, half.y - 0.03);
    kit.upright(vec2(-x, -0.0295), vec2(x, -0.0295), -y, y, [0.85, 0.95], smooth([236, 232, 220], 30));
    let (x, y) = (x - 0.05, y - 0.05);
    kit.upright(vec2(-x, -0.031), vec2(x, -0.031), -y, y, [0.9, 1.0], smooth([212, 206, 184], 40));
    let ridge = |u: f32, high: f32, luck: f32| y * (high + 0.22 * (3.1 * u + luck).sin() + 0.09 * (8.3 * u + 2.0 * luck).sin());
    for (layer, (high, colour)) in [(0.35, [150, 172, 178]), (0.0, cloth[0]), (-0.45, cloth[1])].into_iter().enumerate() {
        let (steps, z) = (14, -0.0325 - 0.0015 * layer as f32);
        for step in 0..steps {
            let [a, b] = [step, step + 1].map(|it| -1.0 + 2.0 * it as f32 / steps as f32);
            let [ya, yb] = [a, b].map(|u| ridge(u, high, 2.3 * layer as f32 + 10.0 * size.x));
            kit.face([vec3(a * x, -y, z), vec3(b * x, -y, z), vec3(b * x, yb, z), vec3(a * x, ya, z)], Vec3::NEG_Z, 0.95, smooth(colour, 40));
        }
    }
}

/// A shrine on a wall, whose board is at the origin.
fn altar(kit: &mut Kit<'_>, wood: Paint) {
    let mut kit = kit.little();
    let gold = smooth([196, 152, 62], 150);
    kit.block_shaded(vec3(-0.18, 0.0, -0.26), vec3(0.18, 0.025, 0.0), wood, [0.75, 0.95], true);
    kit.block_shaded(vec3(-0.18, 0.025, -0.02), vec3(0.18, 0.30, 0.0), wood.shaded(0.9), [0.7, 0.9], true);
    kit.tri([vec3(-0.21, 0.30, -0.022), vec3(0.21, 0.30, -0.022), vec3(0.0, 0.46, -0.022)], Vec3::NEG_Z, 0.9, gold);
    kit.block_shaded(vec3(-0.21, 0.29, -0.03), vec3(0.21, 0.31, 0.0), gold, [0.8, 0.95], true);
    for x in [-0.18, 0.165] {
        kit.block_shaded(vec3(x, 0.025, -0.25), vec3(x + 0.015, 0.09, -0.02), wood, [0.7, 0.9], true);
    }
    // Yellow cloth for the gods hangs from its edge.
    folds(&mut kit, [-0.17, 0.17], [-0.12, 0.01], -0.265, Paint::new(look::CLOTH, [232, 190, 50]));
    for x in [-0.12, 0.12] {
        kit.beam(vec3(x, -0.14, -0.005), vec3(x, 0.0, -0.2), 0.02, 0.02, wood.shaded(0.8));
    }
}

/// Chairs on a porch, with their backs to the wall behind it. The frame is that of the wall: x along it, -z away from it.
pub(crate) fn porch_seats(kit: &mut Kit<'_>, [from, to]: [f32; 2], deep: f32, dice: &Dice) {
    let mut dice = dice.fork(64);
    let seat = dice.pick(&[Prop::WhiteChair, Prop::PlasticChair, Prop::Bench, Prop::WoodChair]);
    let (long, size) = (to - from, seat.size());
    if deep < size.z + 0.8 || long < size.x + 0.1 || dice.chance(0.2) {
        return;
    }
    let count = if seat == Prop::Bench { 1 } else { ((long / (size.x + 0.45)) as usize).clamp(1, 2) };
    kit.furnished(|kit| {
        let mut dice = dice.fork(1);
        for one in 0..count {
            let x = from + long * (one as f32 + 0.5) / count as f32;
            let turn = if seat == Prop::Bench { 0.0 } else { dice.range(-0.3, 0.3) };
            kit.prop_shaded(seat, vec3(x, 0.0, -0.5 * size.z - 0.12), PI + turn, 0.6);
        }
    });
}
