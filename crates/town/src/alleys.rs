//! The narrow ways between houses. Gangs lead away from a street, and alleys along
//! the rows of homes behind it. Their land is set aside while lots are handed out,
//! and a home is only built where one of them reaches its gate.

use std::collections::HashMap;

use glam::{Vec2, vec2};
use studio_core::{BuildingKind, Footing, Network, Pathway, Pavement, Way, right_of};

use crate::dice::Dice;
use crate::layout::{Block, Land, Lot, Taken, setback};
use crate::mesh::Facts;

/// How wide the land of an alley is, and half the width of the path on it.
pub const ALLEY: f32 = 2.8;
const HALF: f32 = 1.2;

/// Metres between the places that are looked at along an alley.
const STEP: f32 = 2.0;

/// A straight stretch of land as wide as an alley.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub from: Vec2,
    pub to: Vec2,
}

impl Strip {
    pub fn block(&self) -> Block {
        let along = self.to - self.from;
        Block {
            middle: self.from.midpoint(self.to),
            right: along.normalize_or(Vec2::X),
            half: 0.5 * vec2(along.length(), ALLEY),
        }
    }
}

/// What there is where an alley might run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Found {
    Open,
    /// A street, which is a way out.
    Street,
    Shut,
}

/// An open stretch along one side of a street, so many metres behind the place
/// where its lots begin. All positions are metres along the street.
#[derive(Clone, Debug)]
pub struct Alley {
    /// 0 for the one behind the first row, 1 for the next one, and so on.
    level: usize,
    back: f32,
    pub from: f32,
    pub to: f32,
    /// Whether it runs into another street at its beginning and at its end.
    out: [bool; 2],
    /// From the first gate at it to the last one.
    gates: Option<(f32, f32)>,
}

/// A way across the rows: from the street to the first alley, or from one alley
/// to the next one.
#[derive(Clone, Copy, Debug)]
struct Link {
    along: f32,
    from: f32,
    to: f32,
    /// The alley that it leads to.
    level: usize,
}

/// The alleys on one side of a street.
#[derive(Clone, Debug)]
pub struct Alleys {
    pub way: usize,
    /// 1 for the right side, -1 for the left one.
    pub side: f32,
    links: Vec<Link>,
    alleys: Vec<Alley>,
}

impl Alleys {
    pub fn new(way: usize, side: f32) -> Self {
        Self { way, side, links: Vec::new(), alleys: Vec::new() }
    }

    /// A place so many metres along the street, and behind the beginning of its lots.
    fn spot(&self, network: &Network, along: f32, back: f32) -> Vec2 {
        let way = &network.ways[self.way];
        let at = way.course.at(along);
        at.place + right_of(at.ahead) * self.side * (way.half_at(along) + setback(way) + back)
    }

    /// The line along the street at so many metres behind the beginning of its lots,
    /// with as many points as its bends need.
    fn trace(&self, network: &Network, from: f32, to: f32, back: f32) -> Vec<Vec2> {
        let count = ((to - from).abs() / 1.5).ceil().max(1.0) as usize;
        let spots = (0..=count).map(|step| self.spot(network, from + (to - from) * step as f32 / count as f32, back));
        simplified(&spots.collect::<Vec<_>>(), 0.10)
    }

    /// Lengthens a stretch that ends at another street until it lies on that.
    fn onto_street(&self, network: &Network, at: f32, back: f32, step: f32) -> f32 {
        let on = |at: f32| network.at(self.spot(network, at, back)).is_some_and(|near| near.edge < -0.5);
        (0..12).map(|number| at + step * number as f32).find(|&at| on(at)).unwrap_or(at)
    }

    /// Keeps the land of a gang free from the street to the alley behind the first
    /// row, which begins at `back`, if it is free now.
    pub fn open(&mut self, land: &Land<'_>, taken: &mut Taken, along: f32, back: f32) -> bool {
        let link = Link { along, from: 0.0, to: back + ALLEY, level: 0 };
        self.link(land, taken, link)
    }

    fn link(&mut self, land: &Land<'_>, taken: &mut Taken, link: Link) -> bool {
        let count = ((link.to - link.from) / STEP).ceil().max(1.0) as usize;
        let back = |step: usize| link.from + (link.to - link.from) * step as f32 / count as f32;
        let spots: Vec<Vec2> = (0..=count).map(|step| self.spot(land.network, link.along, back(step))).collect();
        if spots.windows(2).any(|it| look(land, taken, &Strip { from: it[0], to: it[1] }) != Found::Open) {
            return false;
        }
        taken.keep(Strip { from: spots[0], to: spots[count] });
        self.links.push(link);
        true
    }

    /// The open stretches at a place behind the street that can be reached. Gates
    /// may be anywhere at them.
    pub fn reachable(&self, land: &Land<'_>, taken: &Taken, level: usize, back: f32) -> Vec<Alley> {
        let length = land.network.ways[self.way].course.length;
        let count = (length / STEP) as usize;
        let middle = back + 0.5 * ALLEY;
        let mut found: Vec<Alley> = Vec::new();
        let mut before = Found::Shut;
        let mut from = self.spot(land.network, 0.0, middle);
        for cell in 0..count {
            let (start, end) = (cell as f32 * STEP, (cell + 1) as f32 * STEP);
            let to = self.spot(land.network, end, middle);
            let here = look(land, taken, &Strip { from, to });
            from = to;
            match (here, before) {
                (Found::Open, Found::Open) => found.last_mut().expect("one is open").to = end,
                (Found::Open, _) => found.push(Alley {
                    level,
                    back,
                    from: start,
                    to: end,
                    out: [before == Found::Street, false],
                    gates: None,
                }),
                (Found::Street, Found::Open) => found.last_mut().expect("one is open").out[1] = true,
                _ => {}
            }
            before = here;
        }
        found.retain(|alley| alley.out[0] || alley.out[1] || self.links_to(alley).next().is_some());
        found
    }

    fn links_to(&self, alley: &Alley) -> impl Iterator<Item = &Link> {
        let (level, range) = (alley.level, alley.from..=alley.to);
        self.links.iter().filter(move |it| it.level == level && range.contains(&it.along))
    }

    /// Keeps the land of ways to the next alley free, which begins at `back`: one
    /// every now and then, wherever it can be.
    pub fn go_on(&mut self, land: &Land<'_>, taken: &mut Taken, alley: &Alley, back: f32) {
        const APART: f32 = 46.0;
        let mut starts: Vec<f32> = self.links_to(alley).map(|it| it.along).collect();
        let mut along = alley.from + 2.0;
        while along < alley.to - 1.0 {
            starts.push(along);
            along += 4.0;
        }
        let level = alley.level + 1;
        for along in starts {
            let close = self.links.iter().any(|it| it.level == level && (it.along - along).abs() < APART);
            if !close {
                let link = Link { along, from: alley.back + ALLEY, to: back + ALLEY, level };
                self.link(land, taken, link);
            }
        }
    }

    /// Remembers an alley with the homes that were built at it, from the first gate
    /// to the last one, and keeps its land free.
    pub fn take(&mut self, land: &Land<'_>, taken: &mut Taken, mut alley: Alley, gates: Option<(f32, f32)>) {
        // The ways that lead on have to be reached as well.
        let next = alley.level + 1;
        let on = self.links.iter().filter(|it| it.level == next && (alley.from..=alley.to).contains(&it.along));
        let hull = |a: Option<(f32, f32)>, b: (f32, f32)| Some(a.map_or(b, |a| (a.0.min(b.0), a.1.max(b.1))));
        let wanted = on.fold(gates, |wanted, it| hull(wanted, (it.along, it.along)));
        let Some(wanted) = wanted else { return };
        let (from, to) = self.joined(&alley, wanted);
        for pair in self.trace(land.network, from, to, alley.back + 0.5 * ALLEY).windows(2) {
            taken.keep(Strip { from: pair[0], to: pair[1] });
        }
        // The other row at the same alley came first.
        let same = |it: &&mut Alley| it.level == alley.level && it.from <= to && it.to >= from;
        if let Some(known) = self.alleys.iter_mut().find(same) {
            known.gates = known.gates.map_or(gates, |known| gates.map_or(Some(known), |it| hull(Some(known), it)));
            (known.from, known.to) = (known.from.min(alley.from), known.to.max(alley.to));
            known.out = [known.out[0] || alley.out[0], known.out[1] || alley.out[1]];
        } else {
            alley.gates = gates;
            self.alleys.push(alley);
        }
    }

    /// Lengthens a stretch of an alley until it reaches a way out.
    fn joined(&self, alley: &Alley, (mut from, mut to): (f32, f32)) -> (f32, f32) {
        let mut exits: Vec<f32> = self.links_to(alley).map(|it| it.along).collect();
        exits.extend([(alley.out[0], alley.from - STEP), (alley.out[1], alley.to + STEP)].iter().filter(|it| it.0).map(|it| it.1));
        let away = |at: f32| (from - at).max(at - to).max(0.0);
        let nearest = exits.iter().copied().min_by(|a, b| away(*a).total_cmp(&away(*b)));
        if let Some(nearest) = nearest {
            (from, to) = (from.min(nearest), to.max(nearest));
        }
        // Another one that is not far makes it a way through.
        for exit in exits {
            if (from - exit).max(exit - to) < 14.0 {
                (from, to) = (from.min(exit), to.max(exit));
            }
        }
        (from, to)
    }

    /// The paths that somebody uses: along the gates, and from there to the street.
    pub fn paths(&self, land: &Land<'_>, footing: Footing, wear: f32) -> Vec<Pathway> {
        let mut paths = Vec::new();
        let mut used = vec![false; self.links.len()];
        let deepest = self.alleys.iter().map(|it| it.level).max().unwrap_or(0);
        for level in (0..=deepest).rev() {
            for alley in self.alleys.iter().filter(|it| it.level == level) {
                let inside = |at: f32| (alley.from..=alley.to).contains(&at);
                let on = self.links.iter().zip(&used).filter(|(it, used)| **used && it.level == level + 1 && inside(it.along));
                let stops: Vec<f32> = on.map(|it| it.0.along).chain(alley.gates.iter().flat_map(|it| [it.0, it.1])).collect();
                if stops.is_empty() {
                    continue;
                }
                let wanted = stops.iter().fold((f32::MAX, f32::MIN), |it, &at| (it.0.min(at), it.1.max(at)));
                let (from, to) = self.joined(alley, wanted);
                for (link, used) in self.links.iter().zip(&mut used) {
                    *used |= link.level == level && inside(link.along) && (from..=to).contains(&link.along);
                }
                let middle = alley.back + 0.5 * ALLEY;
                let from = if from < alley.from { self.onto_street(land.network, from, middle, -0.5) } else { from };
                let to = if to > alley.to { self.onto_street(land.network, to, middle, 0.5) } else { to };
                paths.push(path(land, self.trace(land.network, from, to, middle), HALF, footing, wear));
            }
        }
        for (link, _) in self.links.iter().zip(&used).filter(|it| *it.1) {
            // It begins on the asphalt, and ends in the middle of the alley.
            let from = if link.level == 0 { -setback(&land.network.ways[self.way]) - 0.6 } else { link.from - 0.5 * ALLEY };
            let to = link.to - 0.5 * ALLEY;
            let line = [from, to].map(|back| self.spot(land.network, link.along, back));
            paths.push(path(land, line.to_vec(), HALF, footing, wear));
        }
        paths
    }
}

/// Looks at a strip of land: whether an alley can run there.
fn look(land: &Land<'_>, taken: &Taken, strip: &Strip) -> Found {
    let block = strip.block();
    let middle = block.middle;
    let world = 0.5 * land.heights.size() - 4.0;
    if middle.abs().max_element() > world || land.free.iter().any(|it| it.0.distance(middle) < it.1) {
        return Found::Shut;
    }
    if land.network.at(middle).is_some_and(|near| near.edge < 0.6 && !near.bridge) {
        return Found::Street;
    }
    let rise = land.ground(strip.to) - land.ground(strip.from);
    let steep = rise.abs() > 0.22 * strip.from.distance(strip.to) + 0.12;
    if steep || land.network.river_within(middle, 3.0) || land.is_wet(middle) {
        return Found::Shut;
    }
    let mut lots = taken.near(middle, block.half.x + 1.0);
    if lots.any(|lot| lot.block().overlaps(&block, 0.06)) {
        return Found::Shut;
    }
    Found::Open
}

/// A line with no more points than it takes to stay so close to it (Ramer, Douglas
/// and Peucker, 1972).
fn simplified(line: &[Vec2], most: f32) -> Vec<Vec2> {
    let last = line.len() - 1;
    let mut kept = vec![false; line.len()];
    (kept[0], kept[last]) = (true, true);
    let mut spans = vec![(0, last)];
    while let Some((from, to)) = spans.pop() {
        let way = (line[to] - line[from]).normalize_or(Vec2::X);
        let off = |index: usize| (line[index] - line[from]).perp_dot(way).abs();
        let Some(worst) = (from + 1..to).max_by(|&a, &b| off(a).total_cmp(&off(b))) else { continue };
        if off(worst) > most || line[from].distance(line[to]) > 40.0 {
            kept[worst] = true;
            spans.extend([(from, worst), (worst, to)]);
        }
    }
    line.iter().zip(kept).filter(|it| it.1).map(|it| *it.0).collect()
}

/// A path along a line on the ground.
pub fn path(land: &Land<'_>, line: Vec<Vec2>, half: f32, footing: Footing, wear: f32) -> Pathway {
    let points = line.into_iter().map(|place| (place, land.ground(place))).collect();
    Pathway { points, half, footing, wear }
}

/// What the paths beside a street are made of, from a random number: blocks or
/// concrete in a city, and often only earth in a village.
pub fn footing(way: &Way, urban: f32, luck: f32) -> Footing {
    let tidy = if way.damage <= 0.0 { 0.15 } else { 0.0 };
    if luck < 0.18 + 0.30 * urban + tidy {
        Footing::Blocks
    } else if luck < 0.62 + 0.38 * urban {
        Footing::Concrete
    } else {
        Footing::Earth
    }
}

/// Short ways from gates to the asphalt of roads that have no pavement.
pub fn driveways(land: &Land<'_>, lots: &[Lot], facts: &[Facts]) -> Vec<Pathway> {
    let mut paths = Vec::new();
    for (lot, facts) in lots.iter().zip(facts) {
        let other = lot.kind.is_green() || matches!(lot.kind, BuildingKind::TollGate | BuildingKind::Billboard);
        if lot.inner || lot.in_park || other {
            continue;
        }
        let mut dice = Dice::new(lot.seed).fork(41);
        for gate in &facts.ways_in {
            let [a, b] = gate.map(|it| vec2(it.x, it.z));
            let (middle, out) = (a.midpoint(b), -lot.into);
            let Some(near) = land.network.at(middle + out * 0.3) else { continue };
            let way = &land.network.ways[near.way];
            if way.pavement != Pavement::None || near.bridge || !(0.4..7.5).contains(&near.edge) {
                continue;
            }
            let line = vec![middle - out * 0.3, middle + out * (near.edge + 0.9)];
            let half = (0.5 * a.distance(b)).clamp(0.6, 3.4);
            let earth = dice.chance(0.45 * (1.0 - lot.manner.urban));
            let footing = if earth { Footing::Earth } else { Footing::Concrete };
            paths.push(path(land, line, half, footing, dice.range(0.2, 0.9)));
        }
    }
    paths
}

/// Places along paths, half a metre apart, sorted into squares.
struct Places<'a> {
    paths: &'a [Pathway],
    squares: HashMap<(i32, i32), Vec<(Vec2, usize)>>,
}

impl<'a> Places<'a> {
    fn new(paths: &'a [Pathway]) -> Self {
        let mut squares: HashMap<(i32, i32), Vec<(Vec2, usize)>> = HashMap::new();
        for (index, path) in paths.iter().enumerate() {
            for at in Self::along(path) {
                squares.entry(Self::square(at)).or_default().push((at, index));
            }
        }
        Self { paths, squares }
    }

    fn square(at: Vec2) -> (i32, i32) {
        let cell = (at / 16.0).floor().as_ivec2();
        (cell.x, cell.y)
    }

    fn along(path: &Pathway) -> impl Iterator<Item = Vec2> + '_ {
        let inner = path.points.windows(2).flat_map(|it| {
            let (a, b) = (it[0].0, it[1].0);
            let count = (a.distance(b) / 0.5).ceil().max(1.0) as usize;
            (0..count).map(move |step| a.lerp(b, step as f32 / count as f32))
        });
        inner.chain(path.points.last().map(|it| it.0))
    }

    /// The places on paths whose edges are less than `reach` metres away.
    fn near(&self, at: Vec2, reach: f32) -> impl Iterator<Item = (Vec2, usize)> + '_ {
        let (x, y) = Self::square(at);
        let around = (-1..=1).flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy)));
        let around = around.filter_map(|cell| self.squares.get(&cell)).flatten().copied();
        around.filter(move |it| it.0.distance(at) < reach + self.paths[it.1].half)
    }
}

/// The gates of a home, or the middle of its front if it has none.
fn gates<'a>(lot: &'a Lot, facts: &'a Facts) -> impl Iterator<Item = (Vec2, f32)> + 'a {
    let gates = facts.ways_in.iter().map(|[a, b]| {
        let (a, b) = (vec2(a.x, a.z), vec2(b.x, b.z));
        (a.midpoint(b), 0.5 * a.distance(b))
    });
    gates.chain(facts.ways_in.is_empty().then_some((lot.front, 0.6)))
}

fn is_home(lot: &Lot) -> bool {
    lot.inner && !lot.kind.is_green() && lot.kind != BuildingKind::Billboard
}

/// Short ways from gates to the path in front of them, where a bend of it leaves
/// a gap.
pub fn spurs(land: &Land<'_>, paths: &[Pathway], lots: &[Lot], facts: &[Facts]) -> Vec<Pathway> {
    let places = Places::new(paths);
    let mut spurs = Vec::new();
    for (lot, facts) in lots.iter().zip(facts).filter(|it| is_home(it.0)) {
        for (gate, half) in gates(lot, facts) {
            let from = gate - lot.into * 0.2;
            let near = places.near(from, 5.0).filter(|it| (it.0 - from).dot(lot.into) < 0.1);
            let Some((to, path)) = near.min_by(|a, b| a.0.distance(from).total_cmp(&b.0.distance(from))) else { continue };
            let next = &paths[path];
            if from.distance(to) > next.half + 0.35 {
                let line = vec![gate + lot.into * 0.1, to];
                spurs.push(self::path(land, line, half.clamp(0.6, 1.0), next.footing, next.wear));
            }
        }
    }
    spurs
}

/// The homes that nobody can get to: behind other houses, without a path at their
/// gate that leads to a road. `roads` is the network without the paths.
pub fn unreached(roads: &Network, paths: &[Pathway], lots: &[Lot], facts: &[Facts]) -> Vec<usize> {
    let places = Places::new(paths);
    // Its edge has to touch the asphalt.
    let on_road = |path: &Pathway| Places::along(path).any(|at| roads.at(at).is_some_and(|near| near.edge < 0.8 * path.half));
    let mut found: Vec<bool> = paths.iter().map(on_road).collect();
    let mut open: Vec<usize> = (0..paths.len()).filter(|&index| found[index]).collect();
    // From the roads on, wherever one path meets another.
    while let Some(index) = open.pop() {
        for at in Places::along(&paths[index]) {
            for (_, next) in places.near(at, 0.3) {
                if !std::mem::replace(&mut found[next], true) {
                    open.push(next);
                }
            }
        }
    }
    let reached = |lot: &Lot, facts: &Facts| gates(lot, facts).any(|(gate, _)| places.near(gate - lot.into * 0.3, 0.9).any(|it| found[it.1]));
    let lost = lots.iter().zip(facts).enumerate().filter(|(_, (lot, facts))| is_home(lot) && !reached(lot, facts));
    lost.map(|it| it.0).collect()
}
