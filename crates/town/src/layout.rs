//! Where buildings stand. Streets are lined with lots, front to front. Behind
//! them narrow alleys lead to more rows of homes, until the land between the
//! streets is full.

use std::collections::HashMap;

use glam::{Vec2, vec2};
use studio_core::structures::PAVEMENT;
use studio_core::{
    BuildingKind, HeightField, Id, Network, Pathway, Pavement, Pool, RoadKind, Scene, Town, Way, right_of,
};

use crate::alleys::{ALLEY, Alleys, Strip, footing};
use crate::dice::Dice;
use crate::site::Site;

/// A rectangle on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub middle: Vec2,
    /// Which way its first side runs. Its length is 1.
    pub right: Vec2,
    /// Half its size along that side and along the other one.
    pub half: Vec2,
}

impl Block {
    fn corners(&self) -> [Vec2; 4] {
        let (x, y) = (self.right * self.half.x, self.right.perp() * self.half.y);
        [x + y, x - y, -x - y, y - x].map(|it| self.middle + it)
    }

    /// Whether two of them cover the same ground, by more than some metres.
    pub fn overlaps(&self, other: &Self, slack: f32) -> bool {
        let offset = other.middle - self.middle;
        // Apart if a line along one of their sides lies between them.
        [self.right, self.right.perp(), other.right, other.right.perp()].into_iter().all(|axis| {
            let reach = |it: &Self| it.half.x * it.right.dot(axis).abs() + it.half.y * it.right.perp().dot(axis).abs();
            offset.dot(axis).abs() < reach(self) + reach(other) - slack
        })
    }
}

/// A piece of land with a building on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lot {
    /// The town it is part of, or the building that was placed by hand.
    pub owner: Id,
    pub kind: BuildingKind,
    /// Everything about its building follows from this number.
    pub seed: u32,
    /// The middle of its front, east and south.
    pub front: Vec2,
    /// Which way leads from there into it.
    pub into: Vec2,
    pub width: f32,
    pub depth: f32,
    /// How high its yard is.
    pub level: f32,
    /// The lowest ground below it, and how high the street is in front of it.
    pub low: f32,
    pub street: f32,
    /// How much higher the street gets for every metre to the right.
    pub tilt: f32,
    /// Which way the mountains are, where the gods live. Homes and temples are
    /// laid out by it.
    pub uphill: Vec2,
    pub manner: Manner,
    /// It lies at an alley behind other houses.
    pub inner: bool,
    /// It stands on the lawn of a park, and needs no walls around it.
    pub in_park: bool,
    /// How far it is from its front to the edge of the road, in metres.
    pub verge: f32,
    /// Counts the signs along its street, so that each lot gets others than those
    /// next to it. For a clothes shop it says which chain that belongs to.
    pub hand: u32,
}

/// What the town around a lot is like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    pub tradition: f32,
    pub floors: f32,
    /// From 0 in a village to 1 in the middle of a city.
    pub urban: f32,
    pub mess: f32,
    /// How many banners stand along its streets.
    pub signs: f32,
}

impl Lot {
    pub fn right(&self) -> Vec2 {
        vec2(-self.into.y, self.into.x)
    }

    /// A place on the lot: metres to the right of its middle, and into it.
    pub fn at(&self, across: f32, inward: f32) -> Vec2 {
        self.front + self.right() * across + self.into * inward
    }

    pub fn middle(&self) -> Vec2 {
        self.at(0.0, 0.5 * self.depth)
    }

    /// How much higher than its yard the street is, so far to the right of its middle.
    pub fn rise(&self, across: f32) -> f32 {
        self.street + self.tilt * across - self.level
    }

    pub fn corners(&self) -> [Vec2; 4] {
        let half = 0.5 * self.width;
        [
            self.at(-half, 0.0),
            self.at(half, 0.0),
            self.at(half, self.depth),
            self.at(-half, self.depth),
        ]
    }

    /// How far a place lies outside, negative inside.
    pub fn distance(&self, place: Vec2) -> f32 {
        let offset = place - self.middle();
        let q = vec2(offset.dot(self.right()), offset.dot(self.into)).abs()
            - 0.5 * vec2(self.width, self.depth);
        q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
    }

    /// How far whoever is at a place is from the way in, or from the closest paving of a site that is too large for that.
    pub fn away(&self, place: Vec2) -> f32 {
        Site::of(self.kind).map_or_else(|| self.front.distance(place), |it| (it.distance)(self, place).max(0.0))
    }

    pub fn block(&self) -> Block {
        Block { middle: self.middle(), right: self.right(), half: 0.5 * vec2(self.width, self.depth) }
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.block().overlaps(&other.block(), 0.12)
    }
}

/// How far from the edge of a road its lots begin.
pub fn setback(way: &Way) -> f32 {
    match way.kind {
        _ if way.pavement != Pavement::None => PAVEMENT + 0.2,
        RoadKind::Street => 1.2,
        RoadKind::Lane => 0.95,
        RoadKind::Main => 2.9,
        RoadKind::Highway => 12.0,
    }
}

/// Everything that decides where one can build.
pub struct Land<'a> {
    pub network: &'a Network,
    pub heights: &'a HeightField,
    pub sea: Option<f32>,
    pub pools: &'a [Pool],
    /// The highest place in the world.
    pub summit: Vec2,
    /// Circles where nobody builds: the middle of each, and how far it reaches.
    pub free: Vec<(Vec2, f32)>,
}

impl Land<'_> {
    /// The highest place of a terrain, found on a coarse grid.
    pub fn summit_of(heights: &HeightField) -> Vec2 {
        let side = heights.resolution();
        let step = (side / 256).max(1);
        let all = heights.heights();
        let places = (0..side).step_by(step).flat_map(|z| (0..side).step_by(step).map(move |x| (x, z)));
        let best = places.max_by(|a, b| all[a.1 * side + a.0].total_cmp(&all[b.1 * side + b.0]));
        let (x, z) = best.unwrap_or_default();
        vec2(x as f32, z as f32) * heights.spacing() - 0.5 * heights.size()
    }

    pub fn ground(&self, place: Vec2) -> f32 {
        self.heights.height(place.x, place.y)
    }

    /// Whether a place lies in a lake, or hardly above it.
    pub fn is_wet(&self, place: Vec2) -> bool {
        let mut pools = self.pools.iter();
        pools.any(|pool| self.ground(place) < pool.surface + 0.5 && pool.covers(place))
    }

    /// The land of towns that have no houses at all.
    pub fn free_of(towns: &[Town]) -> Vec<(Vec2, f32)> {
        let empty = towns.iter().filter(|it| it.visible && it.density <= 0.0);
        empty.map(|it| (it.centre, it.radius)).collect()
    }
}

/// The land that is taken so far, sorted into squares so that neighbours are found
/// quickly.
#[derive(Default)]
pub struct Taken {
    pub lots: Vec<Lot>,
    /// The paths that lead to them.
    pub paths: Vec<Pathway>,
    squares: HashMap<(i32, i32), Vec<u32>>,
    /// Land that stays open for paths.
    strips: HashMap<(i32, i32), Vec<Block>>,
}

impl Taken {
    const SQUARE: f32 = 32.0;

    fn squares_of(block: &Block) -> impl Iterator<Item = (i32, i32)> + use<> {
        let corners = block.corners();
        let low = corners.into_iter().fold(Vec2::MAX, Vec2::min);
        let high = corners.into_iter().fold(Vec2::MIN, Vec2::max);
        let cell = |at: Vec2| (at / Self::SQUARE).floor().as_ivec2();
        let (low, high) = (cell(low), cell(high));
        (low.y..=high.y).flat_map(move |y| (low.x..=high.x).map(move |x| (x, y)))
    }

    fn is_free(&self, lot: &Lot) -> bool {
        let block = lot.block();
        Self::squares_of(&block).all(|square| {
            let mut lots = self.squares.get(&square).into_iter().flatten();
            let mut strips = self.strips.get(&square).into_iter().flatten();
            lots.all(|&other| !lot.overlaps(&self.lots[other as usize])) && strips.all(|strip| !block.overlaps(strip, 0.04))
        })
    }

    fn take(&mut self, lot: Lot) {
        let index = self.lots.len() as u32;
        for square in Self::squares_of(&lot.block()) {
            self.squares.entry(square).or_default().push(index);
        }
        self.lots.push(lot);
    }

    /// Keeps a strip of land free of houses.
    pub fn keep(&mut self, strip: Strip) {
        let block = strip.block();
        for square in Self::squares_of(&block) {
            self.strips.entry(square).or_default().push(block);
        }
    }

    /// The lots near a place.
    pub fn near(&self, place: Vec2, reach: f32) -> impl Iterator<Item = &Lot> {
        let cell = |at: Vec2| (at / Self::SQUARE).floor().as_ivec2();
        let (low, high) = (cell(place - reach), cell(place + reach));
        let mut found: Vec<u32> = (low.y..=high.y)
            .flat_map(|y| (low.x..=high.x).map(move |x| (x, y)))
            .filter_map(|square| self.squares.get(&square))
            .flatten()
            .copied()
            .collect();
        found.sort_unstable();
        found.dedup();
        found.into_iter().map(|index| &self.lots[index as usize])
    }
}

/// The town that a place belongs to: the one it is closest to the middle of,
/// measured by their size. Towns without houses don't count.
pub fn town_at(towns: &[Town], place: Vec2) -> Option<(&Town, f32)> {
    let shares = towns.iter().filter(|town| town.visible && town.density > 0.0).map(|town| {
        let share = place.distance(town.centre) / town.radius;
        (town, share)
    });
    shares.filter(|it| it.1 < 1.0).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Lines every street of every town with lots.
pub fn lots(scene: &Scene, land: &Land<'_>) -> Taken {
    let mut taken = Taken::default();
    for building in &scene.buildings {
        // What was placed by hand stands where it was put, whatever is there.
        let into = building.inward();
        let front = building.place - into * 0.5 * building.depth;
        let mut lot = Lot {
            owner: building.id,
            kind: building.kind,
            seed: building.seed,
            front,
            into,
            width: building.width,
            depth: building.depth,
            level: 0.0,
            low: 0.0,
            street: 0.0,
            tilt: 0.0,
            uphill: (land.summit - building.place).normalize_or(Vec2::NEG_Y),
            manner: Manner { tradition: 0.6, floors: 3.0, urban: 0.5, mess: 0.4, signs: 0.5 },
            inner: false,
            in_park: false,
            verge: 1.8,
            hand: building.seed.wrapping_mul(31) % 997,
        };
        level(land, &mut lot);
        if matches!(building.kind, BuildingKind::Airport | BuildingKind::Statue | BuildingKind::Quarry) {
            // The centre is graded. The lot corners may lie on a beach or a hillside.
            lot.level = land.ground(building.place) + 0.05;
            lot.low = lot.low.min(lot.level);
        }
        let paved = |it: &&Lot| it.kind == BuildingKind::Parking && it.distance(building.place) < 0.0;
        if matches!(building.kind, BuildingKind::Rental | BuildingKind::PickUp)
            && let Some(yard) = taken.lots.iter().find(paved)
        {
            // It stands on what a car park is paved with.
            (lot.level, lot.street, lot.low) = (yard.level, yard.level, yard.low);
        }
        let gate = match building.kind {
            BuildingKind::Harbour => Some(studio_core::harbour::TOP),
            BuildingKind::CliffTemple => Some(studio_core::cliff_temple::BASE),
            _ => None,
        };
        if let Some(gate) = gate {
            // Its plan counts heights from the sea, on ground that was shaped for it.
            lot.level = land.sea.unwrap_or(0.0);
            lot.street = lot.level + gate;
            lot.low = lot.level - 2.0;
        }
        if building.kind == BuildingKind::TollGate
            && let Some(near) = land.network.at(building.place)
        {
            // It stands on the road itself, and rises with it.
            lot.level = near.station.height;
            let front = land.network.at(lot.front);
            lot.street = front.map_or(lot.level, |near| near.station.height);
        }
        taken.take(lot);
    }
    for index in 0..taken.lots.len() {
        let lot = taken.lots[index];
        let around = |it: &Lot| it.kind == BuildingKind::Park && it.distance(lot.middle()) < 0.0;
        taken.lots[index].in_park = !lot.kind.is_green() && taken.lots.iter().any(around);
    }
    if scene.towns.iter().all(|town| !town.visible || town.density <= 0.0) {
        return taken;
    }

    let mut sides: Vec<Side> = Vec::new();
    for (way, road) in land.network.ways.iter().enumerate() {
        if road.river || road.kind == RoadKind::Highway {
            continue;
        }
        for side in [1.0, -1.0] {
            let mut dice = Dice::new(road.id.0).fork(if side > 0.0 { 1 } else { 2 });
            let depth = match road.kind {
                RoadKind::Lane => dice.range(18.0, 22.0),
                _ if road.half > 5.0 => dice.range(24.0, 29.0),
                _ => dice.range(21.0, 26.0),
            };
            sides.push(Side { way, side, depth, dice, alleys: Alleys::new(way, side) });
        }
    }
    // Wide streets choose first.
    sides.sort_by(|a, b| {
        let half = |it: &Side| land.network.ways[it.way].half;
        half(b).total_cmp(&half(a)).then(a.way.cmp(&b.way))
    });
    landmarks(scene, land, &sides, &mut taken);
    for side in &mut sides {
        front_row(scene, land, side, &mut taken);
    }
    // Use existing shop plots so stations don't displace their neighbours.
    let mut stations: Vec<_> = taken.lots.iter().filter(|lot| lot.kind == BuildingKind::GasStation)
        .map(Lot::middle).collect();
    for lot in &mut taken.lots[scene.buildings.len()..] {
        if lot.kind == BuildingKind::MiniMart && lot.width >= 14.0 && lot.depth >= 22.0
            && lot.level - lot.street <= 0.42
            && stations.iter().all(|at| at.distance(lot.middle()) > 450.0)
        {
            lot.kind = BuildingKind::GasStation;
            stations.push(lot.middle());
        }
    }
    // In every town with enough shops one of them sells clothes: the one closest to its middle that has the room.
    // Along the list of towns the chains take turns.
    let mut middles: HashMap<Id, (f32, usize)> = HashMap::new();
    for (index, lot) in taken.lots.iter().enumerate().skip(scene.buildings.len()) {
        let sells = matches!(lot.kind, BuildingKind::MiniMart | BuildingKind::Cafe) && !lot.inner;
        let fits = (14.0..20.0).contains(&lot.width) && lot.depth >= 18.0 && lot.level - lot.street <= 0.42;
        if let Some((town, share)) = town_at(&scene.towns, lot.middle()).filter(|it| sells && fits && it.0.shops >= 0.3) {
            let best = middles.entry(town.id).or_insert((share, index));
            if share < best.0 {
                *best = (share, index);
            }
        }
    }
    let shops = scene.towns.iter().filter_map(|it| middles.get(&it.id));
    for (turn, &(_, index)) in shops.enumerate() {
        (taken.lots[index].kind, taken.lots[index].hand) = (BuildingKind::ClothesShop, turn as u32);
    }
    // The chain Kilat has a restaurant in every larger town, and in the capital more than one, but never two close to each
    // other, and none where people hold on to their ways. Those at the widest streets are first in this list.
    let mut diners: Vec<(Id, Vec2)> = Vec::new();
    for lot in &mut taken.lots[scene.buildings.len()..] {
        let sells = matches!(lot.kind, BuildingKind::MiniMart | BuildingKind::Cafe) && !lot.inner;
        let fits = (14.0..20.0).contains(&lot.width) && lot.depth >= 21.0 && lot.level - lot.street <= 0.42;
        let Some((town, _)) = town_at(&scene.towns, lot.middle()).filter(|_| sells && fits) else {
            continue;
        };
        let most = if town.tradition < 0.7 && (town.shops >= 0.5 || town.floors >= 3.0) { (town.radius / 300.0) as usize } else { 0 };
        let alone = diners.iter().all(|it| it.1.distance(lot.middle()) > 420.0);
        if alone && diners.iter().filter(|it| it.0 == town.id).count() < most {
            diners.push((town.id, lot.middle()));
            lot.kind = BuildingKind::FastFood;
        }
    }
    // Then row after row behind them, all streets in turn, so that the rows from
    // opposite streets meet in the middle.
    let mut offsets: Vec<f32> = sides.iter().map(|side| side.depth).collect();
    for row in 0..6 {
        for (side, offset) in sides.iter_mut().zip(&mut offsets) {
            *offset = inner_row(scene, land, side, row, *offset, &mut taken);
        }
    }
    for side in &sides {
        let way = &land.network.ways[side.way];
        let middle = way.course.at(0.5 * way.course.length).place;
        let urban = town_at(&scene.towns, middle).map_or(0.2, |(town, share)| urban(town, share));
        let mut dice = side.dice.fork(300);
        let footing = footing(way, urban, dice.unit());
        taken.paths.extend(side.alleys.paths(land, footing, dice.range(0.15, 0.85)));
    }
    taken
}

/// One side of a road.
struct Side {
    way: usize,
    /// 1 for its right, -1 for its left.
    side: f32,
    /// How deep the lots of its first row are.
    depth: f32,
    dice: Dice,
    alleys: Alleys,
}

impl Side {
    /// How deep the lots of a row behind the first one are.
    fn row_depth(&self, row: usize) -> f32 {
        self.dice.fork(100 + row as u32).range(12.5, 16.0)
    }

    /// A lot at so many metres along the road, `behind` metres back from where
    /// lots begin. Without a kind and a height yet.
    fn lot(&self, land: &Land<'_>, along: f32, behind: f32, width: f32, depth: f32) -> Lot {
        let way = &land.network.ways[self.way];
        let at = way.course.at(along);
        let out = right_of(at.ahead) * self.side;
        let edge = way.half_at(along) + setback(way);
        Lot {
            owner: Id::default(),
            kind: BuildingKind::House,
            seed: 0,
            front: at.place + out * (edge + behind),
            into: out,
            width,
            depth,
            level: 0.0,
            low: 0.0,
            street: 0.0,
            tilt: 0.0,
            uphill: Vec2::NEG_Y,
            manner: Manner { tradition: 0.5, floors: 2.0, urban: 0.5, mess: 0.5, signs: 0.5 },
            inner: false,
            in_park: false,
            verge: setback(way) + behind,
            hand: 0,
        }
    }
}

/// Finds out how high the ground below a lot is. Returns how uneven it is.
fn level(land: &Land<'_>, lot: &mut Lot) -> f32 {
    let half = 0.5 * lot.width;
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for across in [-1.0, -0.33, 0.33, 1.0] {
        for inward in [0.0, 0.33, 0.67, 1.0] {
            let ground = land.ground(lot.at(across * half, inward * lot.depth));
            (low, high) = (low.min(ground), high.max(ground));
        }
    }
    let front = land.ground(lot.at(0.0, -0.4));
    // A pavement lies a little above the ground.
    let near = land.network.at(lot.at(0.0, -0.4));
    let kerb = near.map_or(0.0, |near| land.network.ways[near.way].kerb());
    lot.street = front + if kerb > 0.0 && !lot.inner { kerb + 0.03 } else { 0.02 };
    lot.low = low;
    lot.level = (high + 0.05).max(lot.street + 0.03);
    high - low
}

/// Whether a lot can be where it is. If so it gets its height.
fn settle(land: &Land<'_>, lot: &mut Lot, taken: &Taken) -> bool {
    let half_world = 0.5 * land.heights.size() - 4.0;
    let corners = lot.corners();
    if corners.iter().any(|at| at.abs().max_element() > half_world) {
        return false;
    }
    if !taken.is_free(lot) || land.free.iter().any(|it| it.0.distance(lot.middle()) < it.1) {
        return false;
    }
    // Along its edge and across its inside no other road may come close.
    let across = (lot.width / 5.0).ceil() as usize;
    let inward = (lot.depth / 5.0).ceil() as usize;
    for i in 0..=across {
        for j in 0..=inward {
            let x = (i as f32 / across as f32 - 0.5) * lot.width;
            let place = lot.at(x, lot.depth * j as f32 / inward as f32);
            if let Some(near) = land.network.at(place) {
                let margin = setback(&land.network.ways[near.way]) - 0.2;
                if near.edge < margin {
                    return false;
                }
            }
            if land.network.river_within(place, 3.5) {
                return false;
            }
        }
    }
    let uneven = level(land, lot);
    if uneven > 1.7 || land.sea.is_some_and(|sea| lot.low < sea + 1.7) {
        return false;
    }
    !corners.into_iter().any(|at| land.is_wet(at))
}

/// From 0 in a village to 1 in the middle of a city, for a place that is some
/// share of the way from the middle of a town to its edge.
fn urban(town: &Town, share: f32) -> f32 {
    let busy = (town.radius / 700.0).clamp(0.25, 1.0) * (0.35 + 0.65 * town.shops);
    (busy * (1.25 - 0.6 * share)).clamp(0.0, 1.0)
}

/// Fills in what a lot knows about its town.
fn belong(land: &Land<'_>, lot: &mut Lot, town: &Town, share: f32) {
    lot.owner = town.id;
    lot.uphill = (land.summit - town.centre).normalize_or(Vec2::NEG_Y);
    lot.manner = Manner {
        tradition: town.tradition,
        floors: town.floors,
        urban: urban(town, share),
        mess: town.mess,
        signs: town.signs,
    };
}

/// Every town has a temple near its middle, and halls where people meet.
fn landmarks(scene: &Scene, land: &Land<'_>, sides: &[Side], taken: &mut Taken) {
    for town in scene.towns.iter().filter(|town| town.visible && town.density > 0.0) {
        let mut dice = Dice::new(town.seed).fork(77);
        // Places along its streets, those near its middle first.
        let mut places: Vec<(f32, usize, f32)> = Vec::new();
        for (index, side) in sides.iter().enumerate() {
            let way = &land.network.ways[side.way];
            let mut along = 14.0;
            while along < way.course.length - 14.0 {
                let place = way.course.at(along).place;
                let share = place.distance(town.centre) / town.radius;
                if share < 0.9 && town_at(&scene.towns, place).is_some_and(|it| it.0.id == town.id) {
                    places.push((share + dice.range(0.0, 0.35), index, along));
                }
                along += 9.0;
            }
        }
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        let halls = 1 + (town.radius / 330.0) as usize;
        let temples = 1 + (town.radius / 600.0) as usize;
        let wanted = std::iter::repeat_n(BuildingKind::Temple, temples)
            .chain(std::iter::repeat_n(BuildingKind::Hall, halls));
        let mut spots: Vec<Vec2> = Vec::new();
        for kind in wanted {
            let size = kind.size() * dice.range(0.9, 1.08);
            for &(share, index, along) in &places {
                let side = &sides[index];
                let mut lot = side.lot(land, along, 0.0, size.x, size.y);
                // Not next to each other.
                if spots.iter().any(|it| it.distance(lot.front) < 140.0) {
                    continue;
                }
                if settle(land, &mut lot, taken) {
                    belong(land, &mut lot, town, share);
                    lot.kind = kind;
                    lot.seed = dice.seed();
                    spots.push(lot.front);
                    taken.take(lot);
                    break;
                }
            }
        }
    }
}

/// Lots along a road, one next to the other.
fn front_row(scene: &Scene, land: &Land<'_>, side: &mut Side, taken: &mut Taken) {
    let way = &land.network.ways[side.way];
    let mut dice = side.dice.fork(5);
    let length = way.course.length;
    let mut along = 0.0;
    // Every now and then a gang leads to the houses behind.
    let mut until_gang = dice.range(10.0, 40.0);
    let mut last_billboard = f32::MIN;
    // Both sides of a street begin far apart in the row of all signs.
    let mut hand = way.id.0 % 211 * 53 + if side.side > 0.0 { 0 } else { 139 };
    while along < length - 5.0 {
        let place = way.course.at(along + 5.0).place;
        let Some((town, share)) = town_at(&scene.towns, place) else {
            along += 12.0;
            continue;
        };
        if until_gang < 0.0 && town.alleys > 0.0 && side.alleys.open(land, taken, along + 0.5 * ALLEY, side.depth) {
            along += ALLEY;
            until_gang = dice.range(36.0, 58.0);
            continue;
        }
        if !dice.chance(town.density) {
            // A garden, or land that waits for someone, where a billboard earns
            // some money until then.
            let gap = dice.range(8.0, 15.0);
            if along - last_billboard > 28.0 && dice.chance(0.9 * town.signs * town.signs) {
                let wide = dice.range(6.5, 9.0);
                let mut lot = side.lot(land, along + 0.5 * gap, 0.0, wide, dice.range(7.0, 11.0));
                if settle(land, &mut lot, taken) {
                    belong(land, &mut lot, town, share);
                    (lot.kind, lot.seed, lot.hand) = (BuildingKind::Billboard, dice.seed(), hand);
                    hand += 2;
                    taken.take(lot);
                    last_billboard = along;
                }
            }
            along += gap;
            until_gang -= gap;
            continue;
        }
        let (kind, width) = choose(&mut dice, town, share, way);
        let usual = side.depth;
        // Smaller ones where that does not fit.
        let sizes = [
            (kind, width, usual),
            (kind, width, usual * 0.8),
            (BuildingKind::House, dice.range(10.0, 12.5), usual * 0.8),
            (BuildingKind::Cottage, dice.range(7.5, 9.5), usual * 0.66),
            (BuildingKind::Warung, dice.range(6.0, 8.0), 11.0),
        ];
        let seed = dice.seed();
        let mut built = None;
        for (kind, width, depth) in sizes {
            if along + width > length + 1.0 {
                continue;
            }
            let mut lot = side.lot(land, along + 0.5 * width, 0.0, width, depth.max(10.0));
            if settle(land, &mut lot, taken) {
                belong(land, &mut lot, town, share);
                (lot.kind, lot.seed, lot.hand) = (fitting(kind, &lot), seed, hand);
                hand += (width / 4.3).round().max(1.0) as u32;
                taken.take(lot);
                built = Some(width);
                break;
            }
        }
        let step = built.map_or(3.0, |width| width + 0.05);
        along += step;
        until_gang -= step;
    }
}

/// Homes behind the first row, at an alley. Every other row faces away from the
/// street, so that two rows stand back to back, and two share an alley. They are
/// only built where an alley can be reached. Returns how far back the next row
/// begins.
fn inner_row(
    scene: &Scene,
    land: &Land<'_>,
    side: &mut Side,
    row: usize,
    offset: f32,
    taken: &mut Taken,
) -> f32 {
    let mut dice = side.dice.fork(500 + row as u32);
    let away = row % 2 == 1;
    let depth = side.row_depth(row);
    // Where its alley begins, and where its lots do.
    let back = if away { offset + depth } else { offset };
    let front = if away { back } else { back + ALLEY };
    let runs = side.alleys.reachable(land, taken, row.div_ceil(2), back);
    if !away {
        // The next alley lies behind this row and the one after it.
        let next = front + depth + side.row_depth(row + 1);
        for run in &runs {
            side.alleys.go_on(land, taken, run, next);
        }
    }
    for run in runs {
        let mut gates: Option<(f32, f32)> = None;
        let mut along = run.from.max(0.5);
        while along < run.to - 5.0 {
            let place = side.lot(land, along + 5.0, front, 8.0, 8.0).front;
            let Some((town, share)) = town_at(&scene.towns, place) else {
                along += 12.0;
                continue;
            };
            if town.density <= 0.0 || !dice.chance((0.25 + 0.75 * town.density) * town.alleys) {
                along += dice.range(7.0, 12.0);
                continue;
            }
            let seed = dice.seed();
            let wide = dice.range(8.5, 13.0);
            let kinds = [
                (BuildingKind::Cottage, 1.6),
                (BuildingKind::House, 1.0 + town.floors * 0.3),
                (BuildingKind::Compound, 0.9 * town.tradition),
                (BuildingKind::Guesthouse, 0.12 * town.shops * town.floors),
            ];
            let kind = dice.weigh(&kinds);
            let sizes = [(wide, depth), (wide * 0.8, depth), (wide * 0.9, depth * 0.78), (7.5, depth * 0.78), (7.5, 9.0)];
            let mut built = None;
            for (width, depth) in sizes {
                if along + width > run.to + 1.0 {
                    continue;
                }
                let middle = along + 0.5 * width;
                let mut lot = side.lot(land, middle, front, width, depth);
                if away {
                    lot.into = -lot.into;
                }
                lot.inner = true;
                if settle(land, &mut lot, taken) {
                    belong(land, &mut lot, town, share);
                    (lot.kind, lot.seed) = (fitting(kind, &lot), seed);
                    taken.take(lot);
                    built = Some(width);
                    // Its gate can be anywhere in the middle of its front.
                    let (first, last) = (middle - 0.38 * width, middle + 0.38 * width);
                    gates = Some(gates.map_or((first, last), |it| (it.0.min(first), it.1.max(last))));
                    break;
                }
            }
            along += built.map_or(2.0, |width| width + if dice.chance(0.14) { 1.6 } else { 0.05 });
        }
        side.alleys.take(land, taken, run, gates);
    }
    // The next row begins behind this one, with an alley if this one faces it.
    if away { back } else { front + depth }
}

/// What is built on a lot at a street, and how wide it is.
fn choose(dice: &mut Dice, town: &Town, share: f32, way: &Way) -> (BuildingKind, f32) {
    use BuildingKind::*;
    let road = way.kind;
    let avenue = way.half > 5.0;
    let busy = match road {
        // Nobody lays ornaments where there is nothing to buy.
        _ if way.pavement == Pavement::Patterned => 1.6,
        RoadKind::Lane => 0.4,
        RoadKind::Main => 0.75,
        _ if avenue => 1.35,
        _ => 1.0,
    };
    let floors = town.floors;
    if dice.chance((town.shops * busy * (1.2 - 0.45 * share)).min(0.95)) {
        let lane = if road == RoadKind::Lane { 1.0 } else { 0.0 };
        let kind = dice.weigh(&[
            (Shophouses, 4.5 * (floors - 1.0).clamp(0.0, 1.5) * (1.0 - 0.8 * lane)),
            (Warung, 1.6 + 2.5 * lane + if floors < 1.5 { 3.0 } else { 0.0 }),
            (MiniMart, 0.5 * (1.0 - lane)),
            (Cafe, 0.9 + 0.8 * town.tradition),
            (Guesthouse, 0.35 * floors),
            (Office, if avenue { 0.55 * floors } else { 0.05 * floors }),
        ]);
        let width = match kind {
            // Whole units of one shop each.
            Shophouses => 4.6 * dice.pick(&[2.0, 3.0, 3.0, 4.0, 4.0, 5.0, 6.0]),
            Warung => dice.range(6.5, 9.5),
            MiniMart => dice.range(14.0, 18.0),
            Cafe => dice.range(12.0, 17.0),
            Guesthouse => dice.range(16.0, 22.0),
            _ => dice.range(18.0, 26.0),
        };
        return (kind, width);
    }
    let traditional = town.tradition;
    let kind = dice.weigh(&[
        (Compound, 2.4 * traditional),
        (House, 1.6 * (1.2 - 0.8 * traditional)),
        (Villa, 0.9 * (1.1 - traditional) * (1.4 - town.mess * 0.5)),
        (Cottage, 0.35 + if floors < 1.5 { 0.8 } else { 0.0 }),
        (Unfinished, 0.05 * floors),
    ]);
    let width = match kind {
        Compound => dice.range(17.0, 24.0),
        Villa => dice.range(13.0, 19.0),
        Cottage => dice.range(8.0, 11.0),
        _ => dice.range(10.5, 15.0),
    };
    (kind, width)
}

/// The kind that was wanted, or one that needs less room.
fn fitting(kind: BuildingKind, lot: &Lot) -> BuildingKind {
    use BuildingKind::*;
    let fits = |width: f32, depth: f32| lot.width >= width && lot.depth >= depth;
    match kind {
        Compound if fits(14.0, 17.0) => Compound,
        Villa if fits(12.0, 15.0) => Villa,
        Guesthouse if fits(12.5, 16.0) => Guesthouse,
        Office if fits(15.0, 16.0) => Office,
        MiniMart if fits(12.0, 15.0) => MiniMart,
        Cafe if fits(10.0, 13.0) => Cafe,
        Shophouses if fits(8.0, 11.0) => Shophouses,
        House if fits(9.0, 12.5) => House,
        Compound | Villa | Guesthouse | Office | MiniMart if fits(9.0, 12.5) => House,
        Temple | Hall | TollGate | Billboard | Warung | Monument | Park | Field | Square | Statue | Quarry => kind,
        Unfinished if fits(9.0, 12.5) => Unfinished,
        _ => Cottage,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Road, RoadPoint};

    /// A small town at two streets that cross.
    pub(crate) fn town() -> (Scene, HeightField) {
        let mut scene = Scene::new(1024.0);
        let road = |id: u32, places: [(f32, f32); 2]| {
            let points = places.map(|(x, z)| RoadPoint { place: vec2(x, z), height: 10.0, bridge: false, tunnel: false });
            Road { id: Id(id), ..Road::new(RoadKind::Street, points.to_vec()) }
        };
        scene.roads = vec![
            road(901, [(-200.0, 0.0), (200.0, 0.0)]),
            road(902, [(0.0, -180.0), (0.0, 180.0)]),
        ];
        scene.towns = vec![Town { id: Id(903), ..Town::new("Desa", Vec2::ZERO, 220.0) }];
        let ground = HeightField::new(1024.0, 1025, vec![10.0; 1025 * 1025]);
        (scene, ground)
    }

    fn built(scene: &Scene, ground: &HeightField) -> Vec<Lot> {
        let network = Network::of(scene);
        let land = Land { network: &network, heights: ground, sea: None, pools: &[], summit: vec2(0.0, -400.0), free: Land::free_of(&scene.towns) };
        lots(scene, &land).lots
    }

    #[test]
    fn lots_fill_the_land_without_touching_each_other_or_the_road() {
        let (scene, ground) = town();
        let lots = built(&scene, &ground);
        assert!(lots.len() > 120, "{}", lots.len());
        let network = Network::of(&scene);
        for (index, lot) in lots.iter().enumerate() {
            for other in &lots[index + 1..] {
                assert!(!lot.overlaps(other), "{lot:?} {other:?}");
            }
            for corner in lot.corners() {
                assert!(network.at(corner).is_none_or(|near| near.edge > 1.5));
            }
            assert!(lot.level >= 10.0 && (lot.low - 10.0).abs() < 1e-3);
        }
        // Some stand at the street, others at alleys behind them.
        assert!(lots.iter().any(|it| it.inner) && lots.iter().any(|it| !it.inner));
        assert!(lots.iter().any(|it| it.kind == BuildingKind::Temple));
    }

    #[test]
    fn a_path_leads_to_every_house() {
        let (scene, ground) = town();
        let network = Network::of(&scene);
        let settled = crate::Settled::new(&scene, &network, &ground, &[]);
        let behind = settled.lots.iter().filter(|it| it.inner).count();
        assert!(behind > 50, "{behind}");
        assert_eq!(settled.unreached(&network), Vec::<usize>::new());
        // Without them nobody gets anywhere.
        let mut cut_off = settled.clone();
        cut_off.paths.clear();
        assert!(cut_off.unreached(&network).len() > behind - 5);
        // None of them runs through a house or a garden, and they are as wide as a
        // motorbike needs.
        for path in &settled.paths {
            assert!(path.half >= 0.6);
            for pair in path.points.windows(2) {
                let middle = pair[0].0.midpoint(pair[1].0);
                for lot in &settled.lots {
                    assert!(lot.distance(middle) > 0.3 || pair[0].0.distance(pair[1].0) < 4.0, "{middle} {lot:?}");
                }
            }
        }
    }

    #[test]
    fn a_town_is_built_the_same_way_every_time() {
        let (mut scene, ground) = town();
        let once = built(&scene, &ground);
        assert_eq!(once, built(&scene, &ground));
        // A field between its houses stays free.
        let field = Town { id: Id(904), density: 0.0, ..Town::new("Sawah", vec2(60.0, 60.0), 40.0) };
        scene.towns.push(field);
        let fewer = built(&scene, &ground);
        assert!(fewer.len() < once.len() - 5 && fewer.iter().all(|it| it.middle().distance(vec2(60.0, 60.0)) >= 40.0));
        scene.towns[0].density = 0.0;
        assert!(built(&scene, &ground).is_empty(), "nobody builds where nothing is wanted");
    }
}
