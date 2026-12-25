//! Traffic lights: which junctions have them, where their traffic waits, and what
//! every light shows at any moment. All of it follows from the roads of a scene,
//! so the paint on the road, the poles beside it, the light that is drawn and
//! whoever drives up to it agree without asking each other.

use std::f32::consts::TAU;

use glam::Vec2;

use crate::network::{CROSSING, Network, scramble};
use crate::{Pavement, RoadKind, Way};

/// How long yellow lasts, and how long everybody waits after it, in seconds.
/// Match town.wgsl.
pub const YELLOW: u8 = 3;
pub const PAUSE: u8 = 2;

/// What traffic comes to before a junction with lights: the line where it stops, the
/// lights, and right after them the crossing for people on foot. Where the road has a
/// planted middle, the lights stand on the end of that. All in metres before the
/// crossing, or before the round corner of a road that nobody crosses on foot.
const LINE: usize = 4;
const LIGHTS: f32 = 2.7;
const TIP: f32 = 0.3;
/// How many metres such a road keeps free for its corners.
const FREE: usize = 3;

/// A road that goes on for fewer metres than this behind a junction leads nowhere, and
/// nobody comes from there.
pub(crate) const ROOM: usize = 16;

/// The shortest piece of a planted middle that has room for lights, in metres.
pub(crate) const SHORTEST: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Red,
    Yellow,
    Green,
}

/// When a light is green, in whole seconds of a cycle that starts again and again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Timing {
    pub cycle: u8,
    /// When its green begins, and how long that lasts.
    pub start: u8,
    pub green: u8,
}

impl Timing {
    /// What the light shows, and for how many more seconds. Matches
    /// `shines` in town.wgsl.
    pub fn at(self, time: f32) -> (Light, f32) {
        let [cycle, start, green] = [self.cycle.max(1), self.start, self.green].map(f32::from);
        let since = (time - start).rem_euclid(cycle);
        let yellow = green + f32::from(YELLOW);
        if since < green {
            (Light::Green, green - since)
        } else if since < yellow {
            (Light::Yellow, yellow - since)
        } else {
            (Light::Red, cycle - since)
        }
    }

    /// How many seconds whoever gets there has to stand until it is green. None at all if it is.
    pub fn holds_up(self, time: f32) -> f32 {
        match self.at(time) {
            (Light::Green, _) => 0.0,
            (Light::Red, left) => left,
            (Light::Yellow, left) => left + f32::from(self.cycle.saturating_sub(self.green + YELLOW)),
        }
    }
}

/// A road that leads up to a junction with lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Approach {
    pub way: usize,
    /// Its traffic follows the road from its beginning. Else it comes the other way.
    pub forward: bool,
    /// The last metre of the road before the junction, as its marks are counted.
    pub last: usize,
    /// People cross it on foot, between the lights and the junction.
    pub crossing: bool,
    pub timing: Timing,
}

impl Approach {
    /// A place so many metres before the junction, in metres from the beginning
    /// of the road.
    pub fn before(&self, metres: f32) -> f32 {
        if self.forward { self.last as f32 + 1.0 - metres } else { self.last as f32 + metres }
    }

    /// Where the crossing begins for its traffic, in metres before the junction.
    fn crossed(&self) -> usize {
        if self.crossing { CROSSING.end } else { FREE }
    }

    /// The metre with the line where its traffic stops, counted from the junction.
    pub(crate) fn line(&self) -> usize {
        self.crossed() + LINE
    }

    /// How many metres before the junction its lights stand.
    pub fn lights(&self) -> f32 {
        self.crossed() as f32 + LIGHTS
    }

    /// Where the planted middle of the road ends, if it has one.
    pub(crate) fn tip(&self) -> f32 {
        self.before(self.crossed() as f32 + TIP)
    }

    /// Where the first car stops.
    pub fn stop(&self) -> f32 {
        self.before(self.line() as f32 + 0.8)
    }

    /// Which way its traffic drives there.
    pub fn ahead(&self, network: &Network) -> Vec2 {
        let ahead = network.ways[self.way].course.at(self.before(0.0)).ahead;
        if self.forward { ahead } else { -ahead }
    }
}

/// A junction with lights.
#[derive(Clone, Debug, PartialEq)]
pub struct Signal {
    pub place: Vec2,
    /// Clockwise as seen from above, which is also the order in which they may go.
    pub approaches: Vec<Approach>,
    /// What each of its roads has of it: the first metre and the last one.
    pub spans: Vec<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub way: usize,
    pub from: usize,
    pub to: usize,
}

/// Only roads with two directions and room for a line have lights. Alleys, toll
/// roads, slip roads and roundabouts do without.
fn may_wait(way: &Way) -> bool {
    let kind = matches!(way.kind, RoadKind::Main | RoadKind::Street);
    kind && way.half >= 3.0 && !way.one_way && !way.river && !way.path
}

/// A road between towns, or a wide one inside of them.
fn is_big(way: &Way) -> bool {
    way.kind == RoadKind::Main || way.half > 5.0
}

/// How much of a junction it is, which decides whether it gets lights.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    /// Two big roads meet.
    Big,
    /// A street meets a big road.
    Mixed,
    /// Streets among themselves.
    Small,
}

impl Rank {
    /// How many of a hundred have lights, where the roads cross and where one ends.
    fn share(self, crossed: bool) -> u32 {
        match (self, crossed) {
            (Self::Big, _) => 100,
            (Self::Mixed, true) => 75,
            (Self::Mixed, false) => 40,
            (Self::Small, true) => 45,
            (Self::Small, false) => 14,
        }
    }

    /// How far away the next lights are at least, in metres.
    fn apart(self) -> f32 {
        match self {
            Self::Big => 60.0,
            Self::Mixed => 115.0,
            Self::Small => 150.0,
        }
    }
}

/// A junction that could have lights.
struct Place {
    signal: Signal,
    rank: Rank,
    crossed: bool,
    /// For everything about it that is left to chance. It stays the same as long as
    /// its roads do.
    luck: u32,
}

/// Finds the junctions with lights. Where big roads meet there are always some, and
/// at a share of the others, never close together.
pub(crate) fn signals(network: &Network) -> Vec<Signal> {
    let mut places = places(network);
    places.retain(|it| it.luck % 100 < it.rank.share(it.crossed));
    // The important ones first, and among those the luckiest.
    places.sort_by_key(|it| (it.rank, !it.crossed, it.luck));
    let mut found: Vec<Signal> = Vec::new();
    for it in places {
        if found.iter().all(|other| other.place.distance(it.signal.place) > it.rank.apart()) {
            found.push(it.signal);
        }
    }
    found
}

/// Every junction where at least three roads lead up to each other.
fn places(network: &Network) -> Vec<Place> {
    /// Places where roads meet that are closer together than this are one junction.
    const TOGETHER: f32 = 24.0;
    let mut meetings: Vec<(Vec2, Span)> = Vec::new();
    for (index, way) in network.ways.iter().enumerate().filter(|(_, way)| may_wait(way)) {
        for it in network.junctions(index).iter().filter(|it| may_wait(&network.ways[it.with])) {
            let along = 0.5 * (it.from + it.to + 1) as f32;
            meetings.push((way.course.at(along).place, Span { way: index, from: it.from, to: it.to }));
        }
    }
    let mut left: Vec<(Vec2, Span)> = meetings;
    let mut found = Vec::new();
    while let Some(first) = left.pop() {
        let mut group = vec![first];
        let mut next = 0;
        while next < group.len() {
            let at = group[next].0;
            let (close, rest) = left.into_iter().partition(|it| it.0.distance(at) < TOGETHER);
            group.extend::<Vec<_>>(close);
            left = rest;
            next += 1;
        }
        let mut spans: Vec<Span> = Vec::new();
        for (_, it) in &group {
            match spans.iter_mut().find(|span| span.way == it.way) {
                Some(span) => (span.from, span.to) = (span.from.min(it.from), span.to.max(it.to)),
                None => spans.push(*it),
            }
        }
        spans.sort_by_key(|it| it.way);
        let mut approaches: Vec<Approach> = Vec::new();
        for span in &spans {
            let way = &network.ways[span.way];
            let metres = way.marks.len();
            let crossing = way.pavement != Pavement::None;
            let new = |forward: bool, last: usize| Approach { way: span.way, forward, last, crossing, timing: Timing::default() };
            if span.from >= ROOM {
                approaches.push(new(true, span.from - 1));
            }
            if metres > span.to + ROOM {
                approaches.push(new(false, span.to + 1));
            }
        }
        if approaches.len() < 3 {
            continue;
        }
        let way = |it: &Approach| &network.ways[it.way];
        // Two big ones that lead the same way are one big road.
        let big = |it: &&Approach| is_big(way(it));
        let several = approaches.iter().filter(big).any(|a| {
            let ahead = a.ahead(network);
            approaches.iter().filter(big).any(|b| ahead.perp_dot(b.ahead(network)).abs() > 0.35)
        });
        let rank = if several {
            Rank::Big
        } else if approaches.iter().any(|it| is_big(way(it))) {
            Rank::Mixed
        } else {
            Rank::Small
        };
        let luck = spans.iter().fold(0x51f7, |luck, span| scramble(luck, network.ways[span.way].id.0));
        let luck = scramble(luck, 0x1a3b);
        // North comes first, then east.
        let turn = |it: &Approach| {
            let from = -it.ahead(network);
            from.x.atan2(-from.y).rem_euclid(TAU)
        };
        approaches.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
        time(&mut approaches, network, luck);
        let place = group.iter().map(|it| it.0).sum::<Vec2>() / group.len() as f32;
        let crossed = approaches.len() > 3;
        found.push(Place { signal: Signal { place, approaches, spans }, rank, crossed, luck });
    }
    found
}

/// Each of the roads goes alone, one after the other, as is usual in Indonesia: that
/// way nobody who turns right meets anybody. Wide ones get more time.
fn time(approaches: &mut [Approach], network: &Network, luck: u32) {
    let green = |it: &Approach| (10.0 + (network.ways[it.way].half - 3.6).clamp(0.0, 6.0)).round() as u8;
    let turn = |it: &Approach| u32::from(green(it) + YELLOW + PAUSE);
    let cycle: u32 = approaches.iter().map(turn).sum();
    let mut start = luck / 100 % cycle;
    for it in approaches.iter_mut() {
        it.timing = Timing { cycle: cycle.min(255) as u8, start: (start % cycle) as u8, green: green(it) };
        start += turn(it);
    }
}

impl Network {
    /// The lights that a road leads up to, in both directions.
    pub fn approaches(&self, way: usize) -> impl Iterator<Item = &Approach> {
        self.signals.iter().flat_map(|it| &it.approaches).filter(move |it| it.way == way)
    }

    /// The part of a junction with lights that a metre of a road lies in.
    pub(crate) fn lit(&self, way: usize, metre: usize) -> Option<Span> {
        let mut spans = self.signals.iter().flat_map(|it| &it.spans);
        spans.find(|it| it.way == way && (it.from..=it.to).contains(&metre)).copied()
    }

    /// Whether the lights of a road stand on its planted middle.
    pub fn is_parted(&self, approach: &Approach) -> bool {
        let lights = approach.before(approach.lights());
        self.islands(approach.way).iter().any(|it| (it.start + 1.0..it.end - 1.0).contains(&lights))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::mark;
    use crate::{Id, Road, RoadPoint};

    fn road(id: u32, kind: RoadKind, width: f32, median: f32, places: [(f32, f32); 2]) -> Road {
        let points = places.map(|place| RoadPoint { place: place.into(), height: 5.0, bridge: false, tunnel: false });
        Road { id: Id(id), width, median, ..Road::new(kind, points.to_vec()) }
    }

    /// An avenue with a planted middle, and a road between towns that crosses it.
    /// Nobody walks along the second one.
    fn crossing() -> Network {
        let avenue = road(1, RoadKind::Street, 16.6, 2.4, [(-200.0, 0.0), (200.0, 0.0)]);
        let main = Road {
            pavement: Some(Pavement::None),
            ..road(2, RoadKind::Main, 7.0, 0.0, [(0.0, -200.0), (0.0, 200.0)])
        };
        Network::new(&[avenue, main], 1024.0)
    }

    #[test]
    fn one_road_after_the_other_has_green() {
        let network = crossing();
        let [signal] = &network.signals[..] else { panic!("{:?}", network.signals) };
        assert_eq!(signal.approaches.len(), 4);
        let round = signal.approaches[0].timing.cycle;
        let mut seen = [0; 4];
        let mut pause = 0;
        for step in 0..4 * u32::from(round) {
            let time = 1000.0 + 0.25 * step as f32 + 0.1;
            let lights: Vec<Light> = signal.approaches.iter().map(|it| it.timing.at(time).0).collect();
            let open: Vec<usize> = (0..4).filter(|it| lights[*it] != Light::Red).collect();
            assert!(open.len() < 2, "{time}: {lights:?}");
            pause += usize::from(open.is_empty());
            for it in open {
                seen[it] += usize::from(lights[it] == Light::Green);
            }
        }
        // Everybody gets at least ten seconds, and between two of them all wait.
        assert!(seen.iter().all(|it| *it >= 40), "{seen:?}");
        assert_eq!(pause, 4 * 4 * usize::from(PAUSE));
        // What a light says about the time that is left is true.
        let timing = signal.approaches[0].timing;
        let (now, left) = timing.at(77.0);
        assert!(timing.at(77.0 + left - 0.05).0 == now && timing.at(77.0 + left + 0.05).0 != now);
    }

    #[test]
    fn traffic_comes_to_the_lights_before_the_crossing() {
        let network = crossing();
        for it in &network.signals[0].approaches {
            let way = &network.ways[it.way];
            let marks = &network.marks[way.marks.clone()];
            // The marks on its way to the junction, metre by metre from there.
            let steps: Vec<u32> = (0..40).map(|step| if it.forward { marks[it.last - step] } else { marks[it.last + step] }).collect();
            let having = |mark: u32| -> Vec<usize> { (0..40).filter(|step| steps[*step] & mark != 0).collect() };
            let stops = having(if it.forward { mark::STOP } else { mark::STOP_BACK });
            assert_eq!(stops, [it.line()]);
            assert!((it.stop() - it.before(it.line() as f32 + 0.5)).abs() < 0.5);
            // The line, the lights, the crossing, and then the junction.
            let zebra = having(mark::ZEBRA);
            assert_eq!(zebra.len(), if it.crossing { 3 } else { 0 });
            assert_eq!(it.crossing, way.pavement != Pavement::None);
            assert!(it.lights() + 1.0 < it.line() as f32);
            assert!(zebra.iter().all(|step| *step as f32 + 1.0 < it.lights()), "{zebra:?} {}", it.lights());
            // They stand on the planted middle, which ends right before the crossing.
            assert_eq!(network.is_parted(it), way.median > 0.0);
            if way.median > 0.0 {
                let end = it.tip();
                assert!(network.islands(it.way).iter().any(|run| run.start == end || run.end == end));
                let to_zebra = (end - it.before(CROSSING.end as f32)).abs();
                assert!(to_zebra < 0.5, "{to_zebra}");
            }
        }
    }

    #[test]
    fn big_roads_have_lights_and_only_some_small_ones() {
        let lit = |roads: &[Road]| Network::new(roads, 4096.0).signals.len();
        let across = [(-100.0, 0.0), (100.0, 0.0)];
        let along = [(0.0, -100.0), (0.0, 100.0)];
        for id in 1..20 {
            let main = road(2 * id, RoadKind::Main, 7.0, 0.0, across);
            assert_eq!(lit(&[main.clone(), road(2 * id + 1, RoadKind::Street, 14.0, 0.0, along)]), 1);
            // Alleys never do.
            assert_eq!(lit(&[main, road(2 * id + 1, RoadKind::Lane, 4.0, 0.0, along)]), 0);
        }
        // A town of small streets, far enough apart that all of them could.
        const STREETS: u32 = 10;
        let place = |number: u32| (number as f32 - 4.5) * 160.0;
        let streets = (0..STREETS).flat_map(|it| {
            let at = place(it);
            [[(-900.0, at), (900.0, at)], [(at, -900.0), (at, 900.0)]]
        });
        let streets: Vec<Road> = (1..).zip(streets).map(|(id, places)| road(id, RoadKind::Street, 7.6, 0.0, places)).collect();
        let network = Network::new(&streets, 4096.0);
        let share = network.signals.len() as f32 / (STREETS * STREETS) as f32;
        assert!((0.25..0.65).contains(&share), "{share}");
        let apart = |a: &Signal, b: &Signal| a == b || a.place.distance(b.place) > Rank::Small.apart();
        assert!(network.signals.iter().all(|a| network.signals.iter().all(|b| apart(a, b))));
    }
}
