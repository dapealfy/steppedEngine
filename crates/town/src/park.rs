//! Open land in towns: parks with trees, benches and lamps along their lanes,
//! sports grounds, and paved squares.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::{BuildingKind, HeightField, Lamp, Network, RoadKind, Trees, right_of};

use crate::carving::Masonry;
use crate::dice::Dice;
use crate::layout::{Lot, Manner};
use crate::mesh::{Kit, Paint, Plant, look};
use crate::roof::{Crown, Roof, Under};
use crate::style::Style;

/// Something that stands beside a lane of a park.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub kind: PieceKind,
    pub foot: Vec3,
    /// Which way it looks, east and south.
    pub ahead: Vec2,
    pub seed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceKind {
    Bench,
    Lamp,
    Bin,
    /// A small open pavilion to sit in.
    Pavilion,
    /// Swings and a slide.
    Playground,
    /// Marks a corner of the park.
    Stone,
}

impl PieceKind {
    /// How far it reaches from its foot, and how tall it is.
    pub fn size(self) -> [f32; 2] {
        match self {
            Self::Bench => [1.4, 1.2],
            Self::Lamp => [0.8, 4.6],
            Self::Bin => [0.5, 1.2],
            Self::Pavilion => [3.6, 5.5],
            Self::Playground => [5.5, 4.0],
            Self::Stone => [0.4, 1.4],
        }
    }
}

/// What is played on a part of a sports ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Game {
    /// Nothing in particular: a wide lawn in front of a stage with a flag.
    Parade,
    Football,
    Basketball,
    Volleyball,
    Tennis,
}

/// A part of a sports ground: where its middle lies, across and into the lot, and
/// how far it reaches from there.
#[derive(Clone, Copy, Debug)]
struct Ground {
    game: Game,
    middle: Vec2,
    half: Vec2,
}

/// How a sports ground is divided: one field for football, or on the square of a
/// capital a lawn for parades with courts on both sides.
fn grounds(lot: &Lot) -> Vec<Ground> {
    let ground = |game, x: f32, z: f32, hx: f32, hz: f32| Ground { game, middle: vec2(x, z), half: vec2(hx, hz) };
    let (wide, deep) = (lot.width, lot.depth);
    if wide < 240.0 || deep < 120.0 {
        let long = (wide.max(deep) * 0.5 - 4.0).min(55.0);
        let short = (wide.min(deep) * 0.5 - 3.0).min(36.0).min(0.8 * long);
        let (hx, hz) = if wide > deep { (long, short) } else { (short, long) };
        return vec![ground(Game::Football, 0.0, 0.5 * deep, hx, hz)];
    }
    let edge = 0.5 * wide - 24.0;
    let inner = 0.25 * wide + 9.0;
    let strip = 0.5 * (edge + inner);
    let mut all = vec![
        ground(Game::Parade, 0.0, 0.5 * (15.0 + deep - 4.0), inner - 9.0, 0.5 * (deep - 19.0)),
        ground(Game::Football, -strip, 0.5 * deep + 8.0, 21.0, 0.5 * deep - 24.0),
    ];
    // Two courts side by side, as many rows as there is room for.
    let mut z = 34.0;
    for game in [Game::Tennis, Game::Tennis, Game::Volleyball, Game::Basketball] {
        let (hx, hz) = match game {
            Game::Tennis => (7.0, 13.6),
            Game::Volleyball => (6.0, 10.6),
            _ => (15.4, 8.8),
        };
        if z + hz > deep - 6.0 {
            break;
        }
        if game == Game::Basketball {
            all.push(ground(game, strip, z + hz - 13.6, hx, hz));
        } else {
            for side in [-1.0, 1.0] {
                all.push(ground(game, strip + side * 10.6, z + hz - 13.6, hx, hz));
            }
        }
        z += 2.0 * hz + 5.0;
    }
    all
}

/// The benches, lamps and trees of every park and sports ground. They leave its
/// lanes, its fields and the buildings in it alone.
pub fn furnish(lots: &[Lot], network: &Network, heights: &HeightField) -> (Vec<Piece>, Vec<Plant>) {
    let (mut pieces, mut plants) = (Vec::new(), Vec::new());
    for (index, lot) in lots.iter().enumerate() {
        if !matches!(lot.kind, BuildingKind::Park | BuildingKind::Field) {
            continue;
        }
        // Other lots that lie in it or beside it.
        let reach = 0.5 * vec2(lot.width, lot.depth).length();
        let others: Vec<&Lot> = lots
            .iter()
            .enumerate()
            .filter(|(other, it)| {
                let near = it.middle().distance(lot.middle()) < reach + 0.5 * vec2(it.width, it.depth).length();
                *other != index && near && !matches!(it.kind, BuildingKind::Park | BuildingKind::Field)
            })
            .map(|it| it.1)
            .collect();
        let grounds = if lot.kind == BuildingKind::Field { grounds(lot) } else { Vec::new() };
        let place = Place { lot, others, grounds, network, heights };
        let half = 0.5 * lot.width - 0.8;
        for (across, inward) in [(-half, 0.8), (half, 0.8), (half, lot.depth - 0.8), (-half, lot.depth - 0.8)] {
            let at = lot.at(across, inward);
            if place.is_free(at, 0.6) && network.at(at).is_none_or(|it| it.edge > 2.0) {
                pieces.push(Piece { kind: PieceKind::Stone, foot: place.stand(at), ahead: -lot.into, seed: lot.seed });
            }
        }
        place.along_lanes(&mut pieces);
        place.trees(&mut pieces, &mut plants);
    }
    (pieces, plants)
}

/// A park with everything that one has to know about it.
struct Place<'a> {
    lot: &'a Lot,
    others: Vec<&'a Lot>,
    grounds: Vec<Ground>,
    network: &'a Network,
    heights: &'a HeightField,
}

impl Place<'_> {
    fn stand(&self, at: Vec2) -> Vec3 {
        vec3(at.x, self.heights.height(at.x, at.y), at.y)
    }

    /// Whether nothing else is within so many metres of a place in the park.
    fn is_free(&self, at: Vec2, room: f32) -> bool {
        let offset = at - self.lot.front;
        let local = vec2(offset.dot(self.lot.right()), offset.dot(self.lot.into));
        let played = self.grounds.iter().any(|it| {
            let q = (local - it.middle).abs() - it.half;
            q.max_element() < room
        });
        !played && self.lot.distance(at) < -0.4 && self.others.iter().all(|it| it.distance(at) > room)
    }

    /// Lamps and benches by turns on both sides of every lane.
    fn along_lanes(&self, pieces: &mut Vec<Piece>) {
        const APART: f32 = 11.0;
        for (index, way) in self.network.ways.iter().enumerate() {
            if way.river || way.kind != RoadKind::Lane {
                continue;
            }
            let mut dice = Dice::new(way.id.0.wrapping_mul(97) ^ self.lot.seed);
            let mut number = 0;
            let mut along = 6.0;
            while along < way.course.length - 5.0 {
                let station = way.course.at(along);
                let side = if number % 4 < 2 { 1.0 } else { -1.0 };
                let out = right_of(station.ahead) * side;
                let kind = if number % 2 == 0 { PieceKind::Lamp } else { PieceKind::Bench };
                let aside = if kind == PieceKind::Lamp { 0.55 } else { 0.95 };
                let at = station.place + out * (way.half_at(along) + aside);
                along += APART;
                number += 1;
                let crossing = self.network.at_without(at, index).is_some_and(|it| it.edge < 2.4);
                if crossing || !self.is_free(at, 0.9) {
                    continue;
                }
                let piece = Piece { kind, foot: self.stand(at), ahead: -out, seed: dice.seed() };
                pieces.push(piece);
                if kind == PieceKind::Bench && dice.chance(0.5) {
                    let beside = at + station.ahead * 1.3;
                    pieces.push(Piece { kind: PieceKind::Bin, foot: self.stand(beside), ..piece });
                }
            }
        }
    }

    /// Tall trees around the park, and smaller ones here and there on its lawns.
    fn trees(&self, pieces: &mut Vec<Piece>, plants: &mut Vec<Plant>) {
        let lot = self.lot;
        let mut dice = Dice::new(lot.seed ^ 0x7ea5).fork(1);
        let small = lot.width.min(lot.depth) < 40.0;
        // Where trees stand, and how much room each takes.
        let mut taken: Vec<(Vec2, f32)> = Vec::new();
        let mut add = |at: Vec2, room: f32, asset: &'static str, scale: f32, dice: &mut Dice| -> bool {
            let road = self.network.at(at);
            let lined = road.is_some_and(|it| self.network.ways[it.way].trees != Trees::None && it.edge < 4.4);
            let on_road = road.is_some_and(|it| it.edge < 1.5 + 0.12 * room);
            if lined || on_road || !self.is_free(at, 0.8 + 0.35 * room) {
                return false;
            }
            if taken.iter().any(|it| it.0.distance(at) < 0.5 * (it.1 + room)) {
                return false;
            }
            taken.push((at, room));
            plants.push(Plant { asset, form: dice.next() % 16, place: self.stand(at) - Vec3::Y * 0.04, scale, turn: dice.range(0.0, TAU) });
            true
        };
        // Pavilions and swings first, where there is room between the lanes.
        if lot.kind == BuildingKind::Park {
            let wanted = ((lot.width * lot.depth / 9000.0) as usize).clamp(1, 7);
            let mut built: Vec<Vec2> = Vec::new();
            for _ in 0..80 {
                if built.len() >= wanted {
                    break;
                }
                let kind = if built.len() == 1 { PieceKind::Playground } else { PieceKind::Pavilion };
                let room = kind.size()[0] + 1.6;
                let spot = lot.at(dice.range(-0.46, 0.46) * lot.width, dice.range(0.06, 0.94) * lot.depth);
                let lanes = self.network.at(spot).is_none_or(|it| it.edge > room);
                let apart = built.iter().all(|it| it.distance(spot) > 55.0);
                if !lanes || !apart || !self.is_free(spot, room) || lot.distance(spot) > -room {
                    continue;
                }
                built.push(spot);
                // It looks at the closest lane.
                let to = self.network.closest(spot, 90.0).map_or(-lot.into, |it| (it - spot).normalize_or(-lot.into));
                pieces.push(Piece { kind, foot: self.stand(spot), ahead: to, seed: dice.seed() });
            }
        }
        let built: Vec<(Vec2, f32)> = pieces
            .iter()
            .filter(|it| matches!(it.kind, PieceKind::Pavilion | PieceKind::Playground))
            .map(|it| (vec2(it.foot.x, it.foot.z), 2.0 * it.kind.size()[0] + 3.0))
            .collect();
        let clear = |at: Vec2| built.iter().all(|it| it.0.distance(at) > 0.5 * it.1 + 1.0);

        // Two rows around it, one behind the gaps of the other.
        let corners = lot.corners();
        for (row, inset) in [4.6, 13.5].into_iter().enumerate() {
            if small && row > 0 {
                break;
            }
            for side in 0..4 {
                let (from, to) = (corners[side], corners[(side + 1) % 4]);
                let long = from.distance(to);
                let ahead = (to - from) / long;
                let inside = (lot.middle() - 0.5 * (from + to)).normalize_or(lot.into);
                let mut along = 5.0 + 5.5 * row as f32;
                while along < long - 4.0 {
                    let at = from + ahead * along + inside * (inset + dice.range(-1.3, 1.3));
                    along += dice.range(8.5, 11.5);
                    // The view along a lane stays open.
                    let near = self.network.at(at).is_some_and(|it| {
                        let way = &self.network.ways[it.way];
                        way.kind == RoadKind::Lane && it.edge < 5.0 && right_of(it.station.ahead).dot(right_of(ahead)).abs() < 0.5
                    });
                    if near || !clear(at) {
                        continue;
                    }
                    let (asset, scale, room) = match dice.weigh(&[(0, 3.0), (1, 1.3), (2, 1.2)]) {
                        0 => ("round_tree", dice.range(0.62, 0.86), 8.5),
                        1 => ("canopy_tree", dice.range(0.44, 0.58), 9.5),
                        _ => ("slim_tree", dice.range(0.9, 1.2), 5.5),
                    };
                    add(at, room, asset, if small { 0.6 * scale } else { scale }, &mut dice);
                }
            }
        }
        // Groves of a few tall trees, away from what one comes to see.
        for _ in 0..(lot.width * lot.depth / 5200.0) as usize {
            let middle = lot.at(dice.range(-0.44, 0.44) * lot.width, dice.range(0.08, 0.92) * lot.depth);
            if !self.is_free(middle, 9.0) || !clear(middle) {
                continue;
            }
            for number in 0..5 + dice.below(5) {
                let at = middle + Vec2::from_angle(number as f32 * 2.4 + dice.unit()) * 4.6 * (number as f32).sqrt();
                let (asset, scale) = dice.weigh(&[(("round_tree", 0.74), 3.0), (("canopy_tree", 0.50), 1.4), (("slim_tree", 1.05), 1.6)]);
                if clear(at) {
                    add(at, 6.8, asset, scale * dice.range(0.84, 1.16), &mut dice);
                }
            }
        }
        // And in between, with flowers below some of them.
        let count = (lot.width * lot.depth / 150.0) as usize;
        let mut beds: Vec<Vec2> = Vec::new();
        for _ in 0..count {
            let at = lot.at(dice.range(-0.49, 0.49) * lot.width, dice.range(0.01, 0.99) * lot.depth);
            if !clear(at) {
                continue;
            }
            let (asset, scale, room) = match dice.weigh(&[(0, 3.0), (1, 1.6), (2, 1.2), (3, 1.0), (4, 0.6)]) {
                0 => ("frangipani", dice.range(0.85, 1.25), 10.0),
                1 => ("flame_tree", dice.range(0.66, 0.95), 12.0),
                2 => ("coconut_palm", dice.range(0.55, 0.85), 9.0),
                3 => ("slim_tree", dice.range(0.55, 0.85), 10.0),
                _ => ("banyan", dice.range(0.62, 0.80), 17.0),
            };
            if add(at, room, asset, scale, &mut dice) && dice.chance(0.4) {
                beds.push(at);
            }
        }
        for bed in beds {
            let kinds = [dice.pick(&[3, 4, 5]), dice.pick(&[0, 1, 6, 7])];
            for number in 0..5 + dice.below(5) {
                let at = bed + Vec2::from_angle(number as f32 * 2.4) * (0.55 + 0.22 * number as f32);
                if !self.is_free(at, 0.5) || self.network.at(at).is_some_and(|it| it.edge < 0.8) {
                    continue;
                }
                plants.push(Plant {
                    asset: "shrub",
                    form: kinds[number % 2],
                    place: self.stand(at) - Vec3::Y * 0.03,
                    scale: dice.range(0.45, 0.85),
                    turn: dice.range(0.0, TAU),
                });
            }
        }
    }
}

/// The fields and courts of a sports ground, with their goals, hoops and nets.
pub fn field(kit: &mut Kit<'_>, lot: &Lot) {
    let dice = Dice::new(lot.seed);
    for (index, ground) in grounds(lot).into_iter().enumerate() {
        let Ground { game, middle, half } = ground;
        let mut dice = dice.fork(index as u32);
        let mut kit = kit.at(vec3(middle.x, 0.0, middle.y), 0.0);
        match game {
            Game::Football => kit.football(half),
            Game::Parade => kit.stage(half, lot, &mut dice),
            Game::Basketball => kit.basketball(half, &mut dice),
            Game::Volleyball => kit.volleyball(half, &mut dice),
            Game::Tennis => kit.tennis(half, &mut dice),
        }
    }
}

/// A square of paving stones with a mosaic. Large ones are guarded by two giants,
/// and small ones have a pillar in the middle.
pub fn square(kit: &mut Kit<'_>, lot: &Lot) {
    let mut dice = Dice::new(lot.seed).fork(3);
    let (half, depth) = (0.5 * lot.width, lot.depth);
    let least = lot.width.min(depth);
    kit.yard(lot, Paint::new(look::PAVERS, [122, 117, 109]).aged(0.45));
    kit.way_in(-1.5, 1.5);
    let paras = Paint::new(look::PARAS, [104, 101, 95]).aged(0.6);
    let masonry = Masonry { body: paras.shaded(0.92), trim: paras, foot: paras.shaded(0.85) };
    if least > 6.0 {
        let radius = 0.40 * least;
        kit.at(vec3(0.0, 0.02, 0.5 * depth), 0.0).mosaic(radius);
    }
    // A band of light stone runs around it.
    if kit.sees(0.3) {
        let light = Paint::new(look::STONE, [178, 172, 158]).aged(0.4);
        let (a, b) = (0.35, 0.75);
        for part in [[-half + a, a, half - a, b], [-half + a, depth - b, half - a, depth - a], [-half + a, b, -half + b, depth - b], [half - b, b, half - a, depth - b]] {
            kit.level(part, 0.012, 0.95, light);
        }
    }
    if least < 12.0 {
        return;
    }
    for (x, z) in [(-1.0, 1.4), (1.0, 1.4), (1.0, depth - 1.4), (-1.0, depth - 1.4)] {
        kit.at(vec3(x * (half - 1.4), 0.0, z), 0.0).stone_lantern(paras);
    }
    if least < 18.0 {
        // A small pillar of remembrance.
        let mut kit = kit.at(vec3(0.0, 0.0, 0.5 * depth), 0.0);
        kit.pedestal(Vec2::splat(1.5), 1.0, &masonry);
        kit.pillar(Vec3::Y, Vec2::splat(0.62), 2.6, &masonry, 1.9);
        return;
    }
    for side in [-1.0, 1.0] {
        kit.at(vec3(side * (half - 3.4), 0.0, 3.4), 0.0).giant(4.6, &masonry);
        // Beds of flowers behind them.
        let x = side * (half - 2.1);
        let (z0, z1) = (7.0, depth - 3.6);
        kit.block(vec3(x - 0.8, -0.3, z0), vec3(x + 0.8, 0.42, z1), masonry.trim);
        kit.level([x - 0.65, z0 + 0.15, x + 0.65, z1 - 0.15], 0.43, 0.85, Paint::new(look::EARTH, [94, 76, 58]));
        let mut z = z0 + 0.6;
        let mut kind = 3;
        while z < z1 - 0.4 {
            if dice.chance(0.25) {
                kind = dice.pick(&[3, 4, 5, 6, 0]);
            }
            kit.plant("shrub", vec3(x + dice.range(-0.2, 0.2), 0.40, z), dice.range(0.6, 0.85), kind);
            z += dice.range(0.65, 0.95);
        }
    }
}

const WHITE: Paint = Paint::new(look::PAINT, [226, 224, 216]).with([40, 0, 0]);

impl Kit<'_> {
    /// Lines on the ground around a rectangle whose middle is the origin.
    fn outline(&mut self, half: Vec2, y: f32, wide: f32) {
        let (x, z, w) = (half.x, half.y, 0.5 * wide);
        for part in [[-x - w, -z - w, x + w, -z + w], [-x - w, z - w, x + w, z + w], [-x - w, -z + w, -x + w, z - w], [x - w, -z + w, x + w, z - w]] {
            self.level(part, y, 0.95, WHITE);
        }
    }

    fn circle(&mut self, middle: Vec3, radius: f32, wide: f32) {
        let steps = if self.near() { 40 } else { 16 };
        let at = |step: usize, r: f32| {
            let way = Vec2::from_angle(step as f32 / steps as f32 * TAU) * r;
            middle + vec3(way.x, 0.0, way.y)
        };
        for step in 0..steps {
            let (a, b) = (radius - 0.5 * wide, radius + 0.5 * wide);
            self.face([at(step, a), at(step + 1, a), at(step + 1, b), at(step, b)], Vec3::Y, 0.95, WHITE);
        }
    }

    /// White lines on grass, and a goal at both ends.
    fn football(&mut self, half: Vec2) {
        // Laid out along its longer side.
        let turn = if half.x > half.y { FRAC_PI_2 } else { 0.0 };
        let half = vec2(half.min_element(), half.max_element());
        let mut kit = self.at(Vec3::ZERO, turn);
        let y = 0.035;
        if kit.sees(0.3) {
            let wide = 0.12;
            kit.outline(half, y, wide);
            // Where lines cross, one lies on the other.
            kit.level([-half.x, -0.5 * wide, half.x, 0.5 * wide], y + 0.004, 0.95, WHITE);
            let size = (half.x / 34.0).min(half.y / 52.0);
            kit.circle(Vec3::Y * (y + 0.008), 9.15 * size, wide);
            for end in [-1.0, 1.0] {
                for (wide_half, deep, above) in [(20.2 * size, 16.5 * size, 0.004), (9.2 * size, 5.5 * size, 0.008)] {
                    let middle = vec3(0.0, 0.0, end * (half.y - 0.5 * deep));
                    kit.at(middle, 0.0).outline(vec2(wide_half, 0.5 * deep), y + above, wide);
                }
            }
        }
        for end in [0.0, PI] {
            kit.at(Vec3::ZERO, end).at(vec3(0.0, 0.0, -half.y), 0.0).goal();
        }
    }

    /// The frame of a goal, open to the back of the origin.
    fn goal(&mut self) {
        let (half, high, deep) = (3.66, 2.44, 1.7);
        for side in [-1.0, 1.0] {
            self.firm_post(vec3(side * half, 0.0, 0.0), [0.12, high]);
        }
        self.firm_sheet([vec3(-half, high, -0.7), vec3(half, high, -0.7), vec3(half, 0.1, -deep), vec3(-half, 0.1, -deep)], 0.1, true);
        if !self.sees(1.0) {
            return;
        }
        for side in [-1.0, 1.0] {
            let x = side * half;
            self.tube(&[vec3(x, -0.2, 0.0), vec3(x, high, 0.0)], &[0.06], self.sides(8), WHITE);
            self.tube(&[vec3(x, high, 0.0), vec3(x, high, -0.7), vec3(x, 0.0, -deep)], &[0.035], self.sides(6), WHITE);
        }
        self.tube(&[vec3(-half, high, 0.0), vec3(half, high, 0.0)], &[0.06], self.sides(8), WHITE);
        if self.near() {
            // Its net, coarser than a real one.
            let mut kit = self.little();
            let cord = Paint::new(look::PAINT, [206, 206, 200]).with([20, 0, 0]);
            for line in 0..=18 {
                let x = -half + 2.0 * half * line as f32 / 18.0;
                kit.tube(&[vec3(x, high, -0.7), vec3(x, 0.0, -deep)], &[0.006], 3, cord);
                kit.tube(&[vec3(x, high, 0.0), vec3(x, high, -0.7)], &[0.006], 3, cord);
            }
            for line in 0..=6 {
                let t = line as f32 / 6.0;
                let (y, z) = (high * t, -deep + (deep - 0.7) * t);
                kit.tube(&[vec3(-half, y, z), vec3(half, y, z)], &[0.006], 3, cord);
            }
        }
    }

    /// The slab of a court in one colour, with its field in another.
    fn slab(&mut self, half: Vec2, field: Vec2, dice: &mut Dice) {
        let colours = [([84, 118, 92], [66, 98, 132]), ([140, 78, 62], [76, 112, 86]), ([74, 104, 128], [150, 88, 66]), ([118, 122, 116], [84, 118, 92])];
        let (around, inside) = dice.pick(&colours);
        self.block(vec3(-half.x, -0.5, -half.y), vec3(half.x, 0.09, half.y), Paint::new(look::CONCRETE, around).aged(0.5));
        self.level([-field.x, -field.y, field.x, field.y], 0.096, 0.95, Paint::new(look::CONCRETE, inside).aged(0.4));
        if self.sees(0.3) {
            self.outline(field, 0.102, 0.06);
        }
    }

    /// A net across the origin, along x.
    pub(crate) fn net(&mut self, half: f32, low: f32, high: f32) {
        let steel = Paint::new(look::PAINT, [64, 78, 88]).with([90, 0, 0]);
        for foot in [-1.0, 1.0].map(|side| vec3(side * half, 0.0, 0.0)) {
            self.firm_post(foot, [0.1, high]);
            if self.sees(0.9) {
                self.tube(&[foot, foot + Vec3::Y * (high + 0.08)], &[0.05], self.sides(8), steel);
            }
        }
        if low < 0.5 {
            self.solid(vec3(-half, low, -0.03), vec3(half, high, 0.03), true);
        }
        if self.sees(0.4) {
            self.beam(vec3(-half, high, 0.0), vec3(half, high, 0.0), 0.02, 0.07, WHITE);
        }
        if self.near() {
            let mut kit = self.little();
            let cord = Paint::new(look::PAINT, [40, 42, 44]).with([20, 0, 0]);
            let count = (2.0 * half / 0.22) as usize;
            for line in 0..=count {
                let x = -half + 2.0 * half * line as f32 / count as f32;
                kit.tube(&[vec3(x, low, 0.0), vec3(x, high, 0.0)], &[0.004], 3, cord);
            }
            let rows = ((high - low) / 0.2).round().max(1.0) as usize;
            for line in 0..rows {
                let y = low + (high - low) * line as f32 / rows as f32;
                kit.tube(&[vec3(-half, y, 0.0), vec3(half, y, 0.0)], &[0.004], 3, cord);
            }
        }
    }

    fn volleyball(&mut self, half: Vec2, dice: &mut Dice) {
        self.slab(half, vec2(4.5, 9.0), dice);
        if self.sees(0.3) {
            for z in [-3.0, 0.0, 3.0] {
                self.level([-4.5, z - 0.03, 4.5, z + 0.03], 0.104, 0.95, WHITE);
            }
        }
        self.net(5.0, 1.45, 2.43);
    }

    fn tennis(&mut self, half: Vec2, dice: &mut Dice) {
        self.slab(half, vec2(5.49, 11.88), dice);
        if self.sees(0.3) {
            for part in [[-4.12, -11.88, -4.06, 11.88], [4.06, -11.88, 4.12, 11.88], [-4.1, -6.43, 4.1, -6.37], [-4.1, 6.37, 4.1, 6.43], [-0.03, -6.4, 0.03, 6.4]] {
                self.level(part, 0.104, 0.95, WHITE);
            }
        }
        self.net(6.2, 0.1, 1.05);
        // A fence behind both ends keeps the balls in.
        let steel = Paint::new(look::PAINT, [70, 96, 80]).with([60, 0, 0]);
        for end in [-1.0, 1.0] {
            let z = end * (half.y - 0.2);
            self.solid(vec3(-half.x + 0.1, 0.0, z - 0.04), vec3(half.x - 0.1, 2.8, z + 0.04), true);
            if self.sees(0.9) {
                for post in 0..=4 {
                    let x = -half.x + 0.1 + (2.0 * half.x - 0.2) * post as f32 / 4.0;
                    self.tube(&[vec3(x, 0.0, z), vec3(x, 2.8, z)], &[0.035], self.sides(6), steel);
                }
                for y in [0.12, 1.45, 2.78] {
                    self.beam(vec3(-half.x + 0.1, y, z), vec3(half.x - 0.1, y, z), 0.035, 0.035, steel);
                }
            }
        }
    }

    fn basketball(&mut self, half: Vec2, dice: &mut Dice) {
        self.slab(half, vec2(14.0, 7.5), dice);
        if self.sees(0.3) {
            self.level([-0.03, -7.5, 0.03, 7.5], 0.104, 0.95, WHITE);
            self.circle(Vec3::Y * 0.104, 1.8, 0.06);
            for end in [-1.0, 1.0] {
                self.at(vec3(end * 11.1, 0.0, 0.0), 0.0).outline(vec2(2.9, 2.45), 0.104, 0.06);
                self.circle(vec3(end * 8.2, 0.104, 0.0), 1.8, 0.06);
            }
        }
        for end in [-1.0, 1.0] {
            self.firm_post(vec3(end * 14.9, 0.0, 0.0), [0.18, 2.9]);
        }
        if !self.sees(1.0) {
            return;
        }
        let steel = Paint::new(look::PAINT, [58, 74, 96]).with([100, 0, 0]);
        let orange = Paint::new(look::PAINT, [206, 92, 40]).with([80, 0, 0]);
        for end in [0.0, PI] {
            let mut kit = self.at(Vec3::ZERO, end);
            let x = 14.0;
            kit.tube(&[vec3(x + 0.9, 0.0, 0.0), vec3(x + 0.9, 2.9, 0.0), vec3(x - 1.05, 3.45, 0.0)], &[0.09, 0.09, 0.06], kit.sides(8), steel);
            kit.block_shaded(vec3(x - 1.2, 2.9, -0.9), vec3(x - 1.15, 3.95, 0.9), WHITE, [0.95, 1.0], true);
            if kit.near() {
                for (a, b) in [((2.92, -0.88), (2.92, 0.88)), ((3.93, -0.88), (3.93, 0.88)), ((3.1, -0.3), (3.1, 0.3)), ((3.55, -0.3), (3.55, 0.3))] {
                    kit.little().beam(vec3(x - 1.21, a.0, a.1), vec3(x - 1.21, b.0, b.1), 0.012, 0.05, orange);
                }
                let ring: Vec<Vec3> = (0..=14).map(|it| {
                    let way = Vec2::from_angle(it as f32 / 14.0 * TAU) * 0.225;
                    vec3(x - 1.2 - 0.38 + way.x, 3.05, way.y)
                }).collect();
                kit.little().tube(&ring, &[0.012], 5, orange);
                let cord = Paint::new(look::PAINT, [224, 222, 214]).with([20, 0, 0]);
                for string in 0..12 {
                    let way = Vec2::from_angle(string as f32 / 12.0 * TAU);
                    let at = |r: f32, y: f32| vec3(x - 1.58 + way.x * r, y, way.y * r);
                    kit.little().tube(&[at(0.225, 3.05), at(0.14, 2.8), at(0.15, 2.62)], &[0.006], 3, cord);
                }
            }
        }
    }

    /// The front of a wide lawn: paving with a roofed stand, and the flag of the
    /// country on a tall pole.
    fn stage(&mut self, half: Vec2, lot: &Lot, dice: &mut Dice) {
        let front = -half.y;
        let wide = (0.45 * half.x).min(38.0);
        let paving = Paint::new(look::PAVERS, [124, 119, 111]).aged(0.45);
        self.block(vec3(-wide, -0.5, front + 2.0), vec3(wide, 0.10, front + 18.0), paving);
        // White and red squares along its edge.
        self.solid(vec3(-wide, 0.0, front + 17.98), vec3(wide, 0.24, front + 18.22), true);
        if self.sees(0.4) {
            let count = 44;
            for one in 0..count {
                let x = -wide + 2.0 * wide * (one as f32 + 0.5) / count as f32;
                let paint = if one % 2 == 0 { WHITE } else { Paint::new(look::PAINT, [30, 30, 32]).with([40, 0, 0]) };
                self.post(vec3(x, 0.0, front + 18.1), vec3(2.0 * wide / count as f32 - 0.02, 0.24, 0.24), paint);
            }
        }
        // The stand looks over the lawn, with its back to the street.
        let style = Style::new(dice, &Manner { tradition: 1.0, ..lot.manner }, true);
        let masonry = style.masonry;
        let (x, z0, z1) = (0.30 * wide, front + 3.0, front + 9.0);
        let floor = 0.95;
        self.block(vec3(-x, 0.0, z0), vec3(x, floor, z1), masonry.trim);
        let mut back = self.at(vec3(0.0, 0.10, z1), PI);
        back.steps(0.0, 5.0, 0.0, [0.0, floor - 0.1], Paint::new(look::STONE, [158, 152, 140]).aged(0.4));
        let eaves = floor + 3.7;
        let columns = 5;
        for column in 0..columns {
            for z in [z0 + 0.4, z1 - 0.4] {
                let at = vec3(-x + 0.4 + (2.0 * x - 0.8) * column as f32 / (columns - 1) as f32, floor, z);
                self.pillar(at, Vec2::splat(0.24), eaves - floor, &masonry, 0.0);
            }
        }
        self.block_shaded(vec3(-x + 0.1, eaves - 0.35, z0 + 0.1), vec3(x - 0.1, eaves, z1 - 0.1), style.trim, [0.6, 0.8], true);
        let walls = vec2(x, 0.5 * (z1 - z0));
        self.hip(&Roof {
            middle: vec2(0.0, 0.5 * (z0 + z1)),
            half: walls + 1.1,
            eaves,
            rise: 2.7,
            cover: style.roof,
            thick: 0.1,
            under: Under::Soffit(walls, style.soffit),
            board: style.board,
            ridge: style.ridge,
            crown: Some(Crown { paint: style.crown, finial: 1.1, horns: 0.9 }),
        });
        let foot = front + 21.0;
        for (step, colour) in [(0, [206, 202, 192]), (1, [176, 40, 38]), (2, [206, 202, 192])] {
            let half = 2.4 - 0.65 * step as f32;
            let low = 0.32 * step as f32;
            self.block(vec3(-half, low - 0.4, foot - half), vec3(half, low + 0.32, foot + half), Paint::new(look::PAINT, colour).with([30, 0, 0]).aged(0.3));
        }
        self.national_flag(vec3(0.0, 0.9, foot), 17.0);
    }

    /// What stands beside a lane of a park. Its front looks to the front.
    pub fn furniture(&mut self, piece: &Piece) {
        let mut dice = Dice::new(piece.seed);
        match piece.kind {
            PieceKind::Bench => {
                self.solid(vec3(-0.85, 0.0, -0.24), vec3(0.85, 0.46, 0.22), true);
                self.solid(vec3(-0.85, 0.46, 0.15), vec3(0.85, 0.87, 0.28), true);
                if !self.sees(0.5) {
                    return;
                }
                let concrete = Paint::new(look::CONCRETE, [170, 165, 154]).aged(0.5);
                let wood = Paint::new(look::WOOD, dice.pick(&[[128, 88, 58], [104, 84, 66], [142, 100, 64]]));
                for side in [-1.0, 1.0] {
                    self.block(vec3(side * 0.62 - 0.05, -0.2, -0.22), vec3(side * 0.62 + 0.05, 0.42, 0.22), concrete);
                    self.beam(vec3(side * 0.62, 0.42, 0.17), vec3(side * 0.62, 0.86, 0.27), 0.08, 0.06, concrete);
                }
                for plank in 0..3 {
                    let z = -0.17 + 0.155 * plank as f32;
                    self.block(vec3(-0.85, 0.42, z - 0.065), vec3(0.85, 0.46, z + 0.065), wood);
                }
                for plank in 0..2 {
                    let y = 0.58 + 0.17 * plank as f32;
                    let z = 0.165 + 0.04 * plank as f32;
                    self.block(vec3(-0.85, y, z), vec3(0.85, y + 0.12, z + 0.035), wood);
                }
            }
            PieceKind::Lamp => {
                let bulbs = Lamp::new(Vec3::Y * 3.55, vec3(1.0, 0.72, 0.42) * 5.0, 11.0);
                self.glows(Lamp { starts: (piece.seed % 97) as f32 / 97.0, ..bulbs });
                self.firm_post(Vec3::ZERO, [0.3, 0.6]);
                self.firm_post(Vec3::ZERO, [0.11, 3.5]);
                if !self.sees(1.3) {
                    return;
                }
                let iron = Paint::new(look::PAINT, [38, 52, 48]).with([70, 0, 0]);
                self.lathe(Vec3::Y * -0.2, &[(0.20, 0.0), (0.20, 0.35), (0.12, 0.45), (0.10, 0.75), (0.055, 0.85), (0.05, 3.5), (0.08, 3.55), (0.04, 3.7)], self.sides(8), iron);
                let bulb = Paint::new(look::LAMP, [255, 214, 150]);
                self.tube(&[vec3(-0.42, 3.36, 0.0), vec3(-0.25, 3.22, 0.0), vec3(0.0, 3.28, 0.0), vec3(0.25, 3.22, 0.0), vec3(0.42, 3.36, 0.0)], &[0.026], self.sides(6), iron);
                for side in [-1.0, 1.0] {
                    let at = vec3(0.42 * side, 3.36, 0.0);
                    self.lathe(at, &[(0.07, 0.0), (0.08, 0.05), (0.05, 0.07)], self.sides(8), iron);
                    self.lathe(at + Vec3::Y * 0.07, &[(0.05, 0.0), (0.14, 0.07), (0.17, 0.17), (0.13, 0.28), (0.0, 0.33)], self.sides(10), bulb);
                }
            }
            PieceKind::Bin => {
                self.firm_post(Vec3::ZERO, [0.42, 0.88]);
                if !self.sees(0.5) {
                    return;
                }
                let colour = dice.pick(&[[46, 92, 62], [186, 150, 44], [150, 52, 42]]);
                let paint = Paint::new(look::PAINT, colour).with([60, 0, 0]);
                self.lathe(Vec3::Y * 0.12, &[(0.17, 0.0), (0.21, 0.55), (0.23, 0.56), (0.23, 0.62), (0.16, 0.74), (0.0, 0.78)], self.sides(10), paint);
                self.beam(vec3(0.0, -0.1, 0.24), vec3(0.0, 0.8, 0.24), 0.05, 0.05, Paint::new(look::PAINT, [60, 62, 64]).with([60, 0, 0]));
            }
            PieceKind::Pavilion => {
                let manner = Manner { tradition: 1.0, floors: 1.0, urban: 0.3, mess: 0.0, signs: 0.0 };
                let mut style = Style::new(&dice.fork(1), &manner, true);
                if dice.chance(0.6) {
                    style.roof = Paint::new(look::THATCH, [118, 104, 80]).aged(0.5);
                    style.ridge = style.roof.shaded(0.8);
                }
                self.at(vec3(0.0, 0.05, 0.0), 0.0).open_pavilion(&mut dice.fork(2), vec2(3.8, 3.4), &style, false);
            }
            PieceKind::Playground => self.playground(&mut dice),
            PieceKind::Stone => {
                self.firm_post(Vec3::ZERO, [0.46, 1.15]);
                if !self.sees(1.2) {
                    return;
                }
                let stone = Paint::new(look::PARAS, [128, 124, 116]).aged(0.6);
                self.post(Vec3::Y * -0.5, vec3(0.42, 1.25, 0.42), stone);
                self.post(Vec3::Y * 0.72, vec3(0.54, 0.1, 0.54), stone);
                self.lathe(Vec3::Y * 0.82, &[(0.16, 0.0), (0.22, 0.12), (0.14, 0.26), (0.0, 0.36)], self.sides(8), stone);
            }
        }
    }

    /// Swings, a slide and a seesaw on sand.
    fn playground(&mut self, dice: &mut Dice) {
        self.level([-5.0, -4.0, 5.0, 4.0], 0.05, 0.95, Paint::new(look::EARTH, [186, 164, 126]));
        // The frames of the swings, the ladder of the slide and the slide, and the seesaw.
        for x in [-4.2, -0.6] {
            self.solid(vec3(x - 0.05, 0.0, -0.9), vec3(x + 0.05, 1.8, 0.9), true);
        }
        self.solid(vec3(2.3, 0.0, 1.4), vec3(2.9, 1.9, 2.2), true);
        self.firm_slab(vec3(2.6, 1.95, 1.4), vec3(2.6, 0.38, -1.9), 0.6, 0.3, true);
        self.firm_slab(vec3(-0.9, 0.31, -2.4), vec3(2.1, 0.81, -2.4), 0.2, 0.2, true);
        if !self.sees(1.0) {
            return;
        }
        let colours = [[196, 52, 44], [44, 96, 164], [226, 178, 44], [60, 132, 78]];
        let first = dice.below(4);
        let paint = |index: usize| Paint::new(look::PAINT, colours[(first + index) % 4]).with([110, 0, 0]);
        let sides = self.sides(8);
        // The swings.
        let (x0, x1, high) = (-4.2, -0.6, 2.5);
        for x in [x0, x1] {
            self.tube(&[vec3(x, 0.0, -1.1), vec3(x, high, 0.0), vec3(x, 0.0, 1.1)], &[0.045], sides, paint(0));
        }
        self.tube(&[vec3(x0, high, 0.0), vec3(x1, high, 0.0)], &[0.045], sides, paint(0));
        if self.sees(0.4) {
            for seat in 0..2 {
                let x = x0 + 1.15 + 1.35 * seat as f32;
                let lean = dice.range(-0.35, 0.35);
                for side in [-0.22, 0.22] {
                    self.tube(&[vec3(x + side, high, 0.0), vec3(x + side, 0.55, lean)], &[0.012], 4, Paint::new(look::PAINT, [120, 122, 124]).with([120, 0, 0]));
                }
                self.block_shaded(vec3(x - 0.26, 0.51, lean - 0.1), vec3(x + 0.26, 0.55, lean + 0.1), paint(2), [0.8, 1.0], true);
            }
        }
        // The slide, with a ladder at its back.
        let top = 1.9;
        for side in [-0.27, 0.27] {
            self.tube(&[vec3(2.6 + side, 0.0, 2.4), vec3(2.6 + side, top + 0.75, 1.5)], &[0.032], sides, paint(1));
            let edge = |z: f32, y: f32| vec3(2.6 + side, y, z);
            self.tube(&[edge(1.4, top + 0.12), edge(-0.9, 0.62), edge(-1.9, 0.38)], &[0.035], sides, paint(1));
        }
        for (a, b) in [((1.4, top), (-0.9, 0.5)), ((-0.9, 0.5), (-1.9, 0.27))] {
            let places = [vec3(2.33, a.1, a.0), vec3(2.87, a.1, a.0), vec3(2.87, b.1, b.0), vec3(2.33, b.1, b.0)];
            self.face(places, Vec3::Y, 0.95, paint(2));
            self.face(places, Vec3::NEG_Y, 0.5, paint(2));
        }
        if self.near() {
            for rung in 1..6 {
                let t = rung as f32 / 6.0;
                let (y, z) = (top * t, 2.4 - 0.72 * t);
                self.beam(vec3(2.33, y, z), vec3(2.87, y, z), 0.04, 0.04, paint(1));
            }
        }
        // The seesaw.
        self.tube(&[vec3(0.6, 0.0, -2.4), vec3(0.6, 0.5, -2.4)], &[0.07], sides, paint(3));
        self.beam(vec3(-0.9, 0.28, -2.4), vec3(2.1, 0.78, -2.4), 0.2, 0.06, paint(2));
    }
}
