//! Life on the beaches: sunbeds under umbrellas, towels, bars under a roof of grass, stands
//! that sell coconuts, surfboards for rent, the chair of a lifeguard, a net for volleyball and
//! the boats of fishermen, pulled up on the sand. Where they stand follows from the island
//! alone: the line that lies about a metre above the sea is followed all the way round, and the
//! more houses, hotels and clubs are close to a stretch of it, the more is going on there. On
//! coasts where nobody lives there is a boat now and then, and nothing else. Where waves come in
//! that one can surf, boards always stand right in front of them.
//!
//! None of it is part of the scene, so it has no number, and no house of the island depends
//! on it. Roads that end at a beach, the harbour and the old boat ramp keep their sand to
//! themselves.

mod things;

use std::collections::{HashMap, HashSet};

pub(crate) use things::surfboard;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::surf::{SPOTS, Spot};
use studio_core::{BuildingKind, HeightField, Network, Town, right_of};

use crate::dice::Dice;
use crate::layout::Lot;
use crate::mesh::Plant;

/// So high above the sea the first row stands, in metres. No wave gets there.
const LINE: f32 = 0.95;
/// Between these heights above the sea the sand is dry, and still sand.
const DRY: [f32; 2] = [0.6, 3.3];
/// How steep sand may be for anything to stand on it, in metres for every metre.
const STEEP: [f32; 2] = [0.012, 0.27];
/// So far from the edge of a road and from a river nothing stands, in metres.
const ROAD: f32 = 5.0;
const RIVER: f32 = 9.0;
/// So far apart the places are that a line along the shore is made of.
const STEP: f32 = 1.5;
/// Around the boards for those who surf nobody lies in the sun, so many metres far.
const ROOM: f32 = 7.5;

/// How high the bed of a sunbed lies above its feet, the seats of a chair, of a stool at a bar
/// and of a lifeguard, the top of a table and that of a bar, in metres.
pub const SUNBED: f32 = 0.34;
pub const CHAIR: f32 = 0.43;
pub const STOOL: f32 = 0.74;
pub const TOWER: f32 = 1.72;
pub const TABLE: f32 = 0.775;
pub const COUNTER: f32 = 1.135;
/// How far in front of the place where its back begins somebody sits on a sunbed.
pub const SEATED: f32 = 0.17;

/// What stands at a place on a beach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampKind {
    /// Two sunbeds under an umbrella.
    Sunbeds,
    Towel,
    /// A table with plastic chairs under an umbrella.
    Table,
    /// A bar under a roof of grass, with stools at its counter.
    Bar,
    /// A stand that sells coconuts and cold drinks.
    Stand,
    /// Surfboards for rent, in a rack.
    Boards,
    /// One of them, stuck into the sand.
    Board,
    /// The high chair of a lifeguard.
    Guard,
    /// A flag that says where to swim.
    Flag,
    /// A net for volleyball.
    Net,
    /// A fishing boat with outriggers, on two logs.
    Boat,
}

impl CampKind {
    /// How far it reaches from its foot along the shore and across it, and how tall it is.
    pub fn size(self) -> Vec3 {
        match self {
            Self::Sunbeds => vec3(1.5, 3.3, 1.5),
            Self::Towel => vec3(0.9, 2.2, 1.2),
            Self::Table => vec3(1.5, 3.0, 1.5),
            Self::Bar => vec3(3.2, 4.8, 2.9),
            Self::Stand => vec3(1.8, 3.0, 1.6),
            Self::Boards => vec3(2.0, 5.4, 0.8),
            Self::Board => vec3(0.4, 2.4, 0.4),
            Self::Guard => vec3(1.1, 2.6, 1.2),
            Self::Flag => vec3(0.5, 3.4, 0.5),
            Self::Net => vec3(5.4, 2.7, 3.0),
            Self::Boat => vec3(2.0, 2.3, 3.7),
        }
    }

    /// How steep the sand may be below it. A field to play on has to be nearly level, and a
    /// bar stands on a deck that makes up for some of it.
    fn steepest(self) -> f32 {
        match self {
            Self::Net => 0.17,
            Self::Bar | Self::Sunbeds => 0.21,
            Self::Table | Self::Stand | Self::Towel => 0.24,
            _ => STEEP[1],
        }
    }
}

/// Something that stands on a beach, with the sea in front of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camp {
    pub kind: CampKind,
    /// The sand below its middle.
    pub foot: Vec3,
    /// Which way leads up the beach, away from the sea, east and south. Its length is 1.
    pub inland: Vec2,
    /// How much the sand rises there for every metre inland.
    pub steep: f32,
    /// What a whole row has in common follows from this number.
    pub seed: u32,
    /// How much goes on around it, from 0 to 1.
    pub life: f32,
}

impl Camp {
    /// How much higher than its foot the sand lies so many metres inland.
    pub(crate) fn sand(&self, inland: f32) -> f32 {
        self.steep * inland
    }

    /// A place of its own into the world: metres to the right as seen from the sea, above its
    /// foot, and inland.
    fn world(&self, at: Vec3) -> Vec3 {
        let flat = right_of(self.inland) * at.x + self.inland * at.z;
        self.foot + vec3(flat.x, at.y, flat.y)
    }

    /// Whether it stands where something else does already.
    fn touches(&self, other: &Self) -> bool {
        let apart = vec2(other.foot.x - self.foot.x, other.foot.z - self.foot.z);
        let (mine, theirs) = (self.kind.size(), other.kind.size());
        apart.dot(right_of(self.inland)).abs() < mine.x + theirs.x - 0.2 && apart.dot(self.inland).abs() < mine.z + theirs.z - 0.2
    }

    /// Numbers of its own, which nothing else in its row shares.
    pub(crate) fn dice(&self) -> Dice {
        Dice::at(vec2(self.foot.x, self.foot.z), self.seed ^ 0x5a17)
    }
}

/// How somebody rests at a place on a beach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lounge {
    /// On a sunbed whose back is raised by so many degrees.
    Sunbed { back: f32 },
    /// On a towel on the sand.
    Towel,
    /// On a plastic chair, at a table or not.
    Chair { table: bool },
    /// On a stool at a bar, with a bar for their feet.
    Stool,
    /// High up on the chair of a lifeguard.
    Tower,
    /// On their feet where they have something to do: behind a bar, or beside their boat.
    Stands,
}

/// A place at a camp for somebody to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    pub lounge: Lounge,
    /// The sand below them, or whatever else their seat stands on.
    pub place: Vec3,
    /// Which way they look, east and south.
    pub facing: Vec2,
    /// From there to where they stand once they get up.
    pub aside: Vec2,
    /// How much what they lie on rises for every metre inland: sunbeds and towels lie as the
    /// sand does.
    pub steep: f32,
}

/// The lots of a scene, sorted into squares so that those near a place are found quickly.
struct Lots<'a> {
    all: &'a [Lot],
    squares: HashMap<(i32, i32), Vec<u32>>,
    /// Those that are too large for a square.
    large: Vec<u32>,
}

impl<'a> Lots<'a> {
    const SQUARE: f32 = 64.0;

    fn new(all: &'a [Lot]) -> Self {
        let mut lots = Self { all, squares: HashMap::new(), large: Vec::new() };
        for (index, lot) in all.iter().enumerate() {
            if vec2(lot.width, lot.depth).length() > Self::SQUARE {
                lots.large.push(index as u32);
            } else {
                lots.squares.entry(Self::square(lot.middle())).or_default().push(index as u32);
            }
        }
        lots
    }

    fn square(at: Vec2) -> (i32, i32) {
        let cell = (at / Self::SQUARE).floor().as_ivec2();
        (cell.x, cell.y)
    }

    /// All that may lie within so many metres of a place.
    fn near(&self, at: Vec2, reach: f32) -> impl Iterator<Item = &'a Lot> {
        let (low, high) = (Self::square(at - reach - 0.5 * Self::SQUARE), Self::square(at + reach + 0.5 * Self::SQUARE));
        let squares = (low.1..=high.1).flat_map(move |y| (low.0..=high.0).map(move |x| (x, y)));
        let found = squares.filter_map(|it| self.squares.get(&it)).flatten().chain(&self.large);
        found.map(|&index| &self.all[index as usize])
    }
}

/// The end of a road that leads down to the sea, and the sand in front of it.
struct Mouth {
    end: Vec2,
    ahead: Vec2,
    half: f32,
}

impl Mouth {
    const LONG: f32 = 70.0;

    fn covers(&self, at: Vec2, room: f32) -> bool {
        let from = at - self.end;
        (-3.0..Self::LONG).contains(&from.dot(self.ahead)) && from.perp_dot(self.ahead).abs() < self.half + 3.0 + room
    }
}

/// A beach with everything that decides what can stand on it.
struct Site<'a> {
    heights: &'a HeightField,
    roads: &'a Network,
    sea: f32,
    lots: Lots<'a>,
    towns: &'a [Town],
    mouths: Vec<Mouth>,
    /// Squares of four metres in which something was planted.
    planted: HashSet<(i32, i32)>,
    /// How much goes on in each square of 24 m that somebody has asked about.
    lively: HashMap<(i32, i32), f32>,
}

impl Site<'_> {
    fn ground(&self, at: Vec2) -> f32 {
        self.heights.height(at.x, at.y)
    }

    /// How much the ground rises for every metre to the east and to the south.
    fn rise(&self, at: Vec2) -> Vec2 {
        const APART: f32 = 2.0;
        let high = |x: f32, z: f32| self.ground(at + vec2(x, z));
        vec2(high(APART, 0.0) - high(-APART, 0.0), high(0.0, APART) - high(0.0, -APART)) / (2.0 * APART)
    }

    /// The place up or down the slope from another one where the ground is so high.
    fn slid(&self, mut at: Vec2, high: f32) -> Option<Vec2> {
        for _ in 0..10 {
            let off = high - self.ground(at);
            if off.abs() < 0.02 {
                return Some(at);
            }
            let rise = self.rise(at);
            if rise.length_squared() < 2e-5 {
                return None;
            }
            at += (rise * off / rise.length_squared()).clamp_length_max(6.0);
        }
        None
    }

    /// From 0 on a coast where nobody lives to 1 where a town, its hotels or a club are close.
    fn life(&mut self, at: Vec2) -> f32 {
        const REACH: f32 = 220.0;
        let cell = (at / 24.0).floor().as_ivec2();
        if let Some(known) = self.lively.get(&(cell.x, cell.y)) {
            return *known;
        }
        use BuildingKind::*;
        let draws = |kind: BuildingKind| match kind {
            NightClub => 16.0,
            Merak => 10.0,
            Guesthouse => 3.5,
            Cafe => 3.0,
            Shophouses | MiniMart | ClothesShop | FastFood | Komang | Cinema | Park | Square | Monument | Statue => 2.0,
            Warung => 1.8,
            Villa => 1.6,
            Temple | GasStation | Rental | Pawnshop | Field => 1.0,
            Office | Hall => 0.8,
            Compound | House | Cottage | Parking | PickUp => 0.45,
            Unfinished => 0.2,
            Harbour | Airport | TollGate | Billboard | FieldBank | Slipway | Quarry | FleaMarket | CliffTemple => 0.0,
        };
        let middle = (cell.as_vec2() + 0.5) * 24.0;
        let near = self.lots.near(middle, REACH).map(|lot| draws(lot.kind) * (1.0 - lot.distance(middle).max(0.0) / REACH).max(0.0));
        // The beach of a town with many shops is full, even where fields lie behind it.
        let towns = self.towns.iter().filter(|town| town.visible && town.density > 0.0 && middle.distance(town.centre) < town.radius + 60.0);
        let town = towns.map(|town| 1.1 * town.shops).fold(0.0, f32::max);
        let life = (near.sum::<f32>() / 26.0).max(town).min(1.0);
        self.lively.insert((cell.x, cell.y), life);
        life
    }

    /// Whether something that needs so much room around it can stand at a place: on dry sand,
    /// away from roads and rivers, and on nobody's land.
    fn is_free(&self, at: Vec2, room: f32) -> bool {
        let high = self.ground(at) - self.sea;
        if at.abs().max_element() > 0.5 * self.heights.size() - 12.0 || !(DRY[0]..DRY[1]).contains(&high) {
            return false;
        }
        if self.roads.at(at).is_some_and(|it| it.edge < ROAD + room) || self.roads.river_within(at, RIVER + room) {
            return false;
        }
        let cell = (at / 4.0).floor().as_ivec2();
        let grows = |x: i32, y: i32| self.planted.contains(&(cell.x + x, cell.y + y));
        if self.mouths.iter().any(|it| it.covers(at, room)) || (-1..=1).any(|x| (-1..=1).any(|y| grows(x, y))) {
            return false;
        }
        self.lots.near(at, room + 50.0).all(|lot| match lot.kind {
            BuildingKind::Harbour => crate::harbour::distance(lot, at) > 45.0 + room,
            BuildingKind::Slipway => lot.distance(at) > 28.0 + room,
            _ => lot.distance(at) > 1.5 + room,
        })
    }

    /// Whether the sea is close below a place: which way leads up the beach there, and how steep
    /// the sand is.
    fn shore(&self, at: Vec2) -> Option<(Vec2, f32)> {
        let rise = self.rise(at);
        let steep = rise.length();
        if !(STEEP[0]..STEEP[1]).contains(&steep) {
            return None;
        }
        let inland = rise / steep;
        let wet = (1..=15).any(|step| self.ground(at - inland * 4.0 * step as f32) < self.sea - 0.1);
        wet.then_some((inland, steep))
    }

    /// How many metres of free sand lie behind a place, up to thirty.
    fn deep(&self, at: Vec2, inland: Vec2) -> f32 {
        (1..=15).map(|step| 2.0 * step as f32).take_while(|far| self.is_free(at + inland * *far, 0.3)).last().unwrap_or(0.0)
    }

    /// A camp at a place, if the sand there is free and even enough for it.
    fn camp(&mut self, kind: CampKind, at: Vec2, seed: u32) -> Option<Camp> {
        let (inland, steep) = self.shore(at).filter(|it| it.1 < kind.steepest())?;
        let foot = vec3(at.x, self.ground(at), at.y);
        let life = self.life(at);
        let camp = Camp { kind, foot, inland, steep, seed, life };
        let size = kind.size();
        // Legs and poles go into the sand where it is uneven, and a bar stands on a deck. What
        // else is large would hang in the air.
        let uneven = match kind {
            CampKind::Bar => 0.45,
            CampKind::Net => 0.3,
            CampKind::Boat | CampKind::Boards => 0.22,
            _ => 0.10,
        };
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, 0.0), (0.0, -1.0), (0.0, 1.0)];
        corners.into_iter().all(|(x, z)| {
            let (x, z) = (x * size.x, z * size.z);
            let there = camp.world(vec3(x, 0.0, z));
            let place = vec2(there.x, there.z);
            self.is_free(place, 0.3) && (self.ground(place) - foot.y - camp.sand(z)).abs() < uneven
        }).then_some(camp)
    }
}

/// The lines along all shores of a scene, a good metre above the sea.
fn lines(site: &Site<'_>) -> Vec<Vec<Vec2>> {
    let heights = site.heights;
    let tiles = (heights.size() / HeightField::TILE) as usize;
    let target = site.sea + LINE;
    let cell = |at: Vec2| {
        let cell = (at / 3.0).floor().as_ivec2();
        (cell.x, cell.y)
    };
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut all = Vec::new();
    for tile in 0..tiles * tiles {
        let (x, z) = (tile % tiles, tile / tiles);
        let (low, high) = heights.bounds(0, x, z);
        if low > target || high < target {
            continue;
        }
        let middle = (vec2(x as f32, z as f32) + 0.5) * HeightField::TILE - 0.5 * heights.size();
        let Some(start) = site.slid(middle, target) else { continue };
        let known = cell(start);
        if (-1..=1).any(|x| (-1..=1).any(|y| seen.contains(&(known.0 + x, known.1 + y)))) {
            continue;
        }
        // Both ways from there, until the line ends or meets one that is known.
        let walk = |side: f32, seen: &mut HashSet<(i32, i32)>| {
            let mut line = Vec::new();
            let mut at = start;
            let mut recent = [cell(at); 4];
            for _ in 0..60_000 {
                let rise = site.rise(at);
                let Some(next) = site.slid(at + right_of(rise.normalize_or_zero()) * side * STEP, target) else { break };
                let here = cell(next);
                let far = next.abs().max_element() > 0.5 * heights.size() - 8.0;
                if far || next.distance(at) < 0.4 * STEP || (!recent.contains(&here) && seen.contains(&here)) {
                    break;
                }
                seen.insert(here);
                recent.rotate_left(1);
                recent[3] = here;
                line.push(next);
                at = next;
            }
            line
        };
        seen.insert(known);
        let mut line = walk(-1.0, &mut seen);
        line.reverse();
        line.push(start);
        line.extend(walk(1.0, &mut seen));
        if line.len() > 8 {
            all.push(line);
        }
    }
    all
}

/// What people set up together along a stretch of beach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Set {
    /// A row of sunbeds, or two.
    Sunbeds,
    Towels,
    /// A bar with tables in front of it.
    Bar,
    Stand,
    /// A rack of surfboards, and some of them in the sand.
    Boards,
    /// A lifeguard between two flags.
    Guard,
    Net,
    Boats,
}

/// What comes next along a beach where so much goes on, and how many metres of it stay empty
/// after that.
fn choose(dice: &mut Dice, life: f32) -> (Option<Set>, f32) {
    use Set::*;
    if life < 0.06 {
        // Where nobody lives, fishermen leave a boat now and then.
        return (dice.chance(0.5).then_some(Boats), dice.range(90.0, 320.0));
    }
    if life < 0.3 {
        let set = dice.weigh(&[(Some(Boats), 3.0), (Some(Towels), 1.0), (Some(Stand), 0.5 + 2.0 * life), (None, 2.0)]);
        return (set, dice.range(14.0, 60.0) * (1.3 - 2.0 * life));
    }
    let busy = (life - 0.3) / 0.7;
    let set = dice.weigh(&[
        (Sunbeds, 2.2 + busy),
        (Towels, 2.0),
        (Bar, 1.6 + busy),
        (Stand, 1.2),
        (Boards, 1.0),
        (Net, 1.3),
        (Guard, 1.2),
        (Boats, 1.0 - 0.5 * busy),
    ]);
    (Some(set), dice.range(2.5, 12.0 - 6.0 * busy))
}

/// Puts everything on the beach along one line.
fn furnish(site: &mut Site<'_>, line: &[Vec2], camps: &mut Vec<Camp>) {
    let total = (line.len() - 1) as f32 * STEP;
    let at = |along: f32| {
        let step = (along / STEP).clamp(0.0, (line.len() - 1) as f32);
        let (from, to) = (line[step as usize], line[(step as usize + 1).min(line.len() - 1)]);
        from.lerp(to, step.fract())
    };
    let mut dice = Dice::at(line[0], 0xbeac);
    let mut along = dice.range(0.0, 20.0);
    // Where the last bar, net and lifeguard are, so that the next ones are not right beside them.
    let mut last = [f32::MIN; 3];
    while along < total {
        let here = at(along);
        let life = site.life(here);
        let Some((inland, _)) = site.shore(here) else {
            along += 3.0;
            continue;
        };
        let (set, gap) = choose(&mut dice, life);
        let apart = match set {
            Some(Set::Bar) => Some((0, 45.0)),
            Some(Set::Net) => Some((1, 90.0)),
            Some(Set::Guard) => Some((2, 120.0)),
            _ => None,
        };
        if apart.is_some_and(|(which, apart)| along - last[which] < apart) {
            along += 2.0;
            continue;
        }
        let seed = dice.seed();
        let deep = site.deep(here, inland);
        let before = camps.len();
        let mut put = |site: &mut Site<'_>, kind: CampKind, place: Vec2| {
            let camp = site.camp(kind, place, seed).filter(|camp| camps.iter().rev().take(48).all(|other| !camp.touches(other)));
            camps.extend(camp);
            camp.is_some()
        };
        let used = match set {
            None => 0.0,
            Some(Set::Sunbeds) => {
                let pairs = 2 + dice.below(2 + (4.0 * life) as usize);
                // Row behind row where the beach is wide, and enough people come.
                let rows = 1 + (((deep - 1.5) / 4.3) as usize).min((3.4 * life) as usize);
                for row in 0..rows {
                    for pair in 0..pairs {
                        let spot = at(along + 1.7 + 3.4 * pair as f32 + 1.7 * row as f32);
                        let back = site.shore(spot).map_or(inland, |it| it.0);
                        put(site, CampKind::Sunbeds, spot + back * (0.6 + 4.3 * row as f32));
                    }
                }
                3.4 * pairs as f32
            }
            Some(Set::Towels) => {
                let count = 1 + dice.below(2 + (3.0 * life) as usize) + (life * deep / 7.0) as usize;
                for _ in 0..count {
                    let spot = at(along + dice.range(0.0, 9.0)) + inland * dice.range(-0.4, (deep - 1.0).max(3.2));
                    // Some come in twos.
                    if put(site, CampKind::Towel, spot) && dice.chance(0.4) {
                        put(site, CampKind::Towel, spot + right_of(inland) * dice.range(1.15, 1.4));
                    }
                }
                9.0
            }
            Some(Set::Bar) => {
                // At the back of the beach, with its tables between it and the sea.
                let back = (deep - 3.0).clamp(5.2, 9.5);
                if put(site, CampKind::Bar, at(along + 4.5) + inland * back) {
                    for table in 0..if back > 8.0 { 6 } else { 3 } {
                        let spot = at(along + 1.2 + 3.3 * (table % 3) as f32) + inland * (dice.range(0.3, 1.0) + 3.6 * (table / 3) as f32);
                        put(site, CampKind::Table, spot);
                    }
                }
                10.0
            }
            Some(Set::Stand) => {
                put(site, CampKind::Stand, at(along + 2.0) + inland * 2.6);
                4.5
            }
            Some(Set::Boards) => {
                put(site, CampKind::Boards, at(along + 2.5) + inland * 2.8);
                for board in 0..1 + dice.below(3) {
                    let spot = at(along + 0.6 + 1.1 * board as f32) + inland * dice.range(-0.6, 0.2);
                    put(site, CampKind::Board, spot);
                }
                6.0
            }
            Some(Set::Guard) => {
                put(site, CampKind::Guard, at(along + 1.5) - inland * 0.6);
                for flag in [-14.0, 17.0] {
                    put(site, CampKind::Flag, at(along + 1.5 + flag) - inland * 1.6);
                }
                4.0
            }
            Some(Set::Net) => {
                put(site, CampKind::Net, at(along + 6.0) + inland * (0.5 * deep).max(3.4));
                12.0
            }
            Some(Set::Boats) => {
                let boats = 1 + dice.below(3);
                for boat in 0..boats {
                    put(site, CampKind::Boat, at(along + 2.4 + 4.8 * boat as f32) + inland * dice.range(0.4, 1.6));
                }
                4.8 * boats as f32
            }
        };
        // Where nothing of it fits, something else may.
        let fits = camps.len() > before;
        if let Some((which, _)) = apart.filter(|_| fits) {
            last[which] = along;
        }
        along += if fits || set.is_none() { used + gap } else { 3.0 };
    }
}

/// Where waves come in that one can surf, boards stand right in front of them: a rack, and some of
/// them in the sand on both sides of it. Nobody should have to look for them along a whole beach, so
/// what stood there before makes room.
fn rent(site: &mut Site<'_>, spot: &Spot, shores: &[Vec<Vec2>], camps: &mut Vec<Camp>) {
    let peak = spot.world(vec2(spot.peak, 0.0));
    let mut places: Vec<Vec2> = shores.iter().flatten().copied().filter(|it| spot.has_beach(*it)).collect();
    places.sort_by(|a, b| a.distance(peak).total_cmp(&b.distance(peak)));
    let mut dice = Dice::at(peak, 0x5f1d);
    let seed = dice.seed();
    let rack = places.into_iter().find_map(|place| {
        let (inland, _) = site.shore(place)?;
        site.camp(CampKind::Boards, place + inland * 2.8, seed)
    });
    let Some(rack) = rack else { return };
    let rests = |it: &Camp| matches!(it.kind, CampKind::Sunbeds | CampKind::Towel) && it.foot.distance(rack.foot) < ROOM;
    camps.retain(|it| !rests(it) && !it.touches(&rack));
    camps.push(rack);
    for along in [-4.7, -3.6, 3.6, 4.7] {
        let there = rack.world(vec3(along, 0.0, dice.range(-1.0, -0.3)));
        let board = site.camp(CampKind::Board, vec2(there.x, there.z), dice.seed()).filter(|it| camps.iter().all(|other| !it.touches(other)));
        camps.extend(board);
    }
}

/// Finds the beaches of a scene and puts on them what belongs there. `roads` are those with
/// the paths between the houses, and `green` is what was planted beside them.
pub fn settle(heights: &HeightField, sea: Option<f32>, roads: &Network, towns: &[Town], lots: &[Lot], green: &[Plant]) -> Vec<Camp> {
    let mut camps = Vec::new();
    let Some(sea) = sea else { return camps };
    let planted = green.iter().map(|it| ((it.place.x / 4.0).floor() as i32, (it.place.z / 4.0).floor() as i32)).collect();
    // Whichever way a road ends close to the sea: the sand beyond it belongs to those who come down it.
    let mut mouths = Vec::new();
    for way in roads.ways.iter().filter(|way| !way.river && !way.path) {
        for (along, side) in [(0.0, -1.0), (way.course.length, 1.0)] {
            let station = way.course.at(along);
            let ahead = station.ahead * side;
            let low = |far: f32| heights.height(station.place.x + ahead.x * far, station.place.y + ahead.y * far) < sea;
            if station.height < sea + 9.0 && (1..=7).any(|step| low(10.0 * step as f32)) {
                mouths.push(Mouth { end: station.place, ahead, half: way.half });
            }
        }
    }
    let mut site = Site { heights, roads, sea, lots: Lots::new(lots), towns, mouths, planted, lively: HashMap::new() };
    let shores = lines(&site);
    for line in &shores {
        furnish(&mut site, line, &mut camps);
    }
    for spot in &SPOTS {
        rent(&mut site, spot, &shores, &mut camps);
    }
    camps
}

#[cfg(test)]
mod tests {
    use studio_core::{Id, Road, RoadKind, RoadPoint, Scene};

    use super::*;
    use crate::Settled;
    use crate::mesh::{Detail, Kit, Mesh};

    /// A coast that rises by a tenth out of the sea in its south, up to a level 6 m above it.
    fn coast() -> HeightField {
        let side = 1025;
        let heights = (0..side * side).map(|index| (-0.1 * ((index / side) as f32 - 512.0)).min(6.0));
        HeightField::new(1024.0, side, heights.collect())
    }

    fn road(id: u32, places: [(f32, f32, f32); 2]) -> Road {
        let points = places.map(|(x, z, height)| RoadPoint { place: vec2(x, z), height, bridge: false, tunnel: false });
        Road { id: Id(id), ..Road::new(RoadKind::Street, points.to_vec()) }
    }

    fn town(shops: f32) -> Town {
        Town { id: Id(903), shops, ..Town::new("Pantai", vec2(0.0, -70.0), 260.0) }
    }

    #[test]
    fn the_beach_of_a_town_has_all_that_belongs_there() {
        let mut scene = Scene::new(1024.0);
        scene.sea = Some(0.0);
        scene.roads = vec![road(901, [(-300.0, -70.0, 6.0), (300.0, -70.0, 6.0)])];
        scene.towns = vec![town(0.8)];
        let settled = Settled::new(&scene, &Network::of(&scene), &coast(), &[]);
        assert!(settled.lots.len() > 20 && settled.camps.len() > 80, "{} houses, {} camps", settled.lots.len(), settled.camps.len());
        use CampKind::*;
        for kind in [Sunbeds, Towel, Table, Bar, Stand, Boards, Board, Guard, Flag, Net, Boat] {
            assert!(settled.camps.iter().any(|it| it.kind == kind), "there is no {kind:?}");
        }
        for (index, camp) in settled.camps.iter().enumerate() {
            let place = vec2(camp.foot.x, camp.foot.z);
            // Above the reach of the waves, on sand, with the sea in front of it. The ground of a yard goes over into the
            // slope of the beach.
            assert!((DRY[0]..DRY[1]).contains(&camp.foot.y) && camp.inland.y < -0.9 && (0.04..STEEP[1]).contains(&camp.steep), "{camp:?}");
            assert!(settled.roads.at(place).is_none_or(|it| it.edge > ROAD), "{camp:?} stands at a road");
            assert!(settled.lots.iter().all(|lot| lot.distance(place) > 1.5), "{camp:?} stands on somebody's land");
            assert!(settled.camps[..index].iter().all(|other| !camp.touches(other)), "{camp:?} stands in something else");
        }
        // The same again, whenever it is asked for.
        assert_eq!(settled.camps, Settled::new(&scene, &Network::of(&scene), &coast(), &[]).camps);
    }

    #[test]
    fn where_nobody_lives_there_are_only_boats() {
        let camps = settle(&coast(), Some(0.0), &Network::default(), &[], &[], &[]);
        assert!((1..12).contains(&camps.len()) && camps.iter().all(|it| it.kind == CampKind::Boat), "{camps:?}");
        assert!(settle(&coast(), None, &Network::default(), &[], &[], &[]).is_empty(), "there is no beach without a sea");
    }

    #[test]
    fn where_one_can_surf_boards_stand_right_in_front_of_the_waves() {
        // A straight beach that rises by a tenth, where the waves of one of them come in.
        let (spot, side) = (&SPOTS[0], 2049);
        let heights = (0..side * side).map(|index| {
            let at = vec2((index % side) as f32, (index / side) as f32) * 2.0 - 2048.0;
            (-0.1 * spot.own(at).y).clamp(-6.0, 6.0)
        });
        let camps = settle(&HeightField::new(4096.0, side, heights.collect()), Some(0.0), &Network::default(), &[], &[], &[]);
        let peak = spot.world(vec2(spot.peak, 0.0));
        let close = |kind: CampKind, reach: f32| camps.iter().filter(|it| it.kind == kind && vec2(it.foot.x, it.foot.z).distance(peak) < reach).count();
        assert!(close(CampKind::Boards, 20.0) == 1 && close(CampKind::Board, 25.0) > 1, "{camps:?}");
        for (index, camp) in camps.iter().enumerate() {
            assert!(camps[..index].iter().all(|other| !camp.touches(other)), "{camp:?} stands in something else");
        }
    }

    #[test]
    fn a_road_that_ends_at_the_beach_keeps_its_sand() {
        let mut scene = Scene::new(1024.0);
        scene.roads = vec![road(901, [(0.0, -200.0, 6.0), (0.0, -14.0, 1.4)])];
        let network = Network::of(&scene);
        let camps = settle(&coast(), Some(0.0), &network, &[town(0.9)], &[], &[]);
        assert!(camps.len() > 60, "{}", camps.len());
        let half = network.ways[0].half;
        for camp in &camps {
            assert!(camp.foot.x.abs() > half + 3.0, "{camp:?} stands where the road comes down");
        }
    }

    #[test]
    fn every_camp_is_as_large_as_it_says_at_every_distance() {
        use CampKind::*;
        for (seed, kind) in [Sunbeds, Towel, Table, Bar, Stand, Boards, Board, Guard, Flag, Net, Boat].into_iter().enumerate() {
            for steep in [0.02, 0.16] {
                let foot = vec3(40.0, 1.2, -90.0);
                let camp = Camp { kind, foot, inland: Vec2::from_angle(seed as f32), steep, seed: 77 * seed as u32, life: 1.0 };
                let built = |detail: Detail| {
                    let mut mesh = Mesh::default();
                    Kit::new(&mut mesh, detail, camp.foot, camp.inland).camp(&camp);
                    mesh
                };
                let size = kind.size();
                let reach = size.x.max(size.z) + 0.9;
                let near = built(Detail::Near);
                let mut last = usize::MAX;
                for detail in Detail::ALL {
                    let mesh = built(detail);
                    assert!(mesh.triangles() <= last && mesh.lamps == near.lamps, "{kind:?} {detail:?}");
                    last = mesh.triangles();
                    let count = mesh.corners.len() as u32;
                    assert!(mesh.indices.iter().chain(&mesh.small).all(|it| *it < count));
                    for corner in &mesh.corners {
                        let from = Vec3::from(corner.position) - foot;
                        assert!(from.is_finite() && vec2(from.x, from.z).abs().max_element() < reach, "{kind:?} {detail:?}: a corner {from} from its foot");
                        assert!((-0.9..size.y).contains(&from.y), "{kind:?} {detail:?}: a corner {} above its foot", from.y);
                    }
                }
                assert!(!near.is_empty() || !near.props.is_empty(), "{kind:?}");
                // What stops people is known from afar, and lies where the camp is.
                for firm in &built(Detail::Far).firm {
                    assert!(firm.soft && firm.places.iter().all(|it| (*it - foot).abs().max_element() < reach + 3.0), "{kind:?}");
                }
                for rest in camp.rests() {
                    let from = rest.place - foot;
                    assert!(vec2(from.x, from.z).length() < reach && from.y.abs() < 1.5 && (rest.facing.length() - 1.0).abs() < 1e-3, "{kind:?} {rest:?}");
                }
            }
        }
    }
}
