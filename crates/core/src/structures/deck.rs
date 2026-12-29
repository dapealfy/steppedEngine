//! The decks of bridges and tunnels: where their stations are, and how high they carry a
//! road at a place, for whoever drives there without the physics. A deck leads straight from
//! one station to the next and from one of its edges to the other in eight steps, as its
//! triangles do, so it is not quite the smooth curve of its road.

use std::ops::Range;

use glam::{Vec2, vec2};

use super::{BRIDGE_RIM, DECK, Frame, LIP, TUNNEL_MOUTH, frames, frames_every};
use crate::{Network, STOREY, Way, right_of};

/// A bridge is built in pieces that are no longer than this, in metres.
const LONGEST: f32 = 120.0;
/// How many straight steps lead from the middle of a deck to its edge.
const STEPS: f32 = 4.0;
/// Two stretches of a deck may be this far apart where they meet, in metres.
const SEAM: f32 = 0.05;

/// How far the top of a deck lies above the middle line of its road, so many metres to the
/// side of that: it falls off as the road does, a hair above the asphalt.
pub(super) fn top(across: f32) -> f32 {
    LIP - 0.02 * ((across * across + 0.25).sqrt() - 0.5)
}

/// The stations of a bridge, for each piece of it that is built by itself. The deck reaches
/// onto the ground at both ends.
pub(super) fn of_bridge(way: &Way, bridge: &Range<f32>) -> Vec<Vec<Frame>> {
    let (start, end) = ((bridge.start - DECK).max(0.0), (bridge.end + DECK).min(way.course.length));
    let mut pieces = Vec::new();
    let mut from = start;
    while from < end - 0.5 {
        let to = (from + LONGEST).min(end);
        pieces.push(frames(way, from..to));
        from = to;
    }
    pieces
}

/// The stations of the deck in a tunnel. It reaches beyond where the ground opens before
/// each mouth, and they are close together, so that walls on curves stay behind what is
/// fixed to them.
pub(super) fn of_tunnel(way: &Way, tunnel: &Range<f32>) -> Vec<Frame> {
    let reach = TUNNEL_MOUTH + 0.5;
    let deck = (tunnel.start - reach).max(0.0)..(tunnel.end + reach).min(way.course.length);
    frames_every(way, deck, 2.0)
}

/// A piece of a deck.
struct Piece {
    /// A box around it, seen from above.
    low: Vec2,
    high: Vec2,
    /// Half the width of its road.
    half: f32,
    stations: Vec<Frame>,
    /// The deck goes on before its first station, and behind its last one.
    goes_on: [bool; 2],
}

/// All decks of a network.
#[derive(Default)]
pub struct Decks {
    pieces: Vec<Piece>,
}

impl Decks {
    pub fn new(network: &Network) -> Self {
        let mut pieces = Vec::new();
        for way in &network.ways {
            let bridges = way.bridges.iter().map(|it| of_bridge(way, it));
            let tunnels = way.tunnels.iter().map(|it| vec![of_tunnel(way, it)]);
            for deck in bridges.chain(tunnels) {
                let last = deck.len() - 1;
                for (index, stations) in deck.into_iter().enumerate() {
                    let places = stations.iter().map(|it| vec2(it.place.x, it.place.z));
                    let (low, high) = places.fold((Vec2::MAX, Vec2::MIN), |(low, high), at| (low.min(at), high.max(at)));
                    let reach = way.half + BRIDGE_RIM + SEAM;
                    pieces.push(Piece { low: low - reach, high: high + reach, half: way.half, stations, goes_on: [index > 0, index < last] });
                }
            }
        }
        Self { pieces }
    }

    /// How high a deck carries the road at a place, if there is one about as high as `level`.
    /// Where two of them lie on each other, as at the end of a ramp, that is the upper one.
    pub fn at(&self, place: Vec2, level: f32) -> Option<f32> {
        let near = self.pieces.iter().filter(|it| place.cmpge(it.low).all() && place.cmple(it.high).all());
        let tops = near.filter_map(|it| it.top(place)).filter(|(_, top)| (top - level).abs() < STOREY);
        tops.reduce(closer).map(|it| it.1)
    }
}

/// Of two stretches that may carry a place, each with how far the place lies beyond its ends,
/// the one that it lies on, and of two such the upper one.
fn closer(one: (f32, f32), other: (f32, f32)) -> (f32, f32) {
    if (one.0 - other.0).abs() < 1e-3 {
        (one.0, one.1.max(other.1))
    } else if one.0 < other.0 {
        one
    } else {
        other
    }
}

impl Piece {
    /// How high its asphalt is at a place that lies on it, and before that how far the place
    /// lies beyond the ends of the stretch between two stations that carries it.
    fn top(&self, place: Vec2) -> Option<(f32, f32)> {
        let last = self.stations.len().saturating_sub(2);
        let flat = |it: glam::Vec3| vec2(it.x, it.z);
        let mut found: Option<(f32, f32)> = None;
        for (index, pair) in self.stations.windows(2).enumerate() {
            let (a, b) = (flat(pair[0].place), flat(pair[1].place));
            let long = a.distance(b).max(1e-3);
            let ahead = (b - a) / long;
            let aside = (place - a).dot(right_of(ahead));
            if aside.abs() > self.half + BRIDGE_RIM {
                continue;
            }
            // In a bend its stations are turned against each other, and the lines across it
            // fan out between them.
            let [from, to] = [0, 1].map(|it| flat(pair[it].right).dot(ahead));
            let straight = (place - a).dot(ahead);
            let far = straight - aside * (from + (to - from) * (straight / long).clamp(0.0, 1.0));
            let beyond = (-far).max(far - long).max(0.0);
            let ends = far < 0.0 && index == 0 && !self.goes_on[0] || far > long && index == last && !self.goes_on[1];
            if ends || beyond > SEAM {
                continue;
            }
            // From the middle to an edge it goes down in straight steps, and is level beyond.
            let step = (aside.abs() / self.half * STEPS).min(STEPS - 1e-3);
            let (inner, outer) = (step.floor() * self.half / STEPS, (step.floor() + 1.0) * self.half / STEPS);
            let above = top(inner) + (top(outer) - top(inner)) * step.fract();
            let share = (far / long).clamp(0.0, 1.0);
            let height = pair[0].place.y + (pair[1].place.y - pair[0].place.y) * share + above;
            found = Some(found.map_or((beyond, height), |it| closer(it, (beyond, height))));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use glam::vec3;

    use super::*;
    use crate::structures::{Structures, material};
    use crate::{HeightField, Id, Road, RoadKind, RoadPoint};

    /// A road that climbs over a crest on a bridge, turns, and dips through a tunnel.
    fn network() -> Network {
        let points = [
            (-300.0, 0.0, 10.0, false, false),
            (-200.0, 0.0, 12.0, true, false),
            (-120.0, 0.0, 19.0, true, false),
            (-40.0, 10.0, 14.0, false, false),
            (40.0, 60.0, 9.0, false, true),
            (60.0, 150.0, 8.0, false, false),
            (60.0, 260.0, 11.0, false, false),
        ];
        let points = points.map(|(x, z, height, bridge, tunnel)| RoadPoint { place: vec2(x, z), height, bridge, tunnel });
        Network::new(&[Road { id: Id(1), ..Road::new(RoadKind::Main, points.to_vec()) }], 1024.0)
    }

    #[test]
    fn decks_are_where_their_triangles_are() {
        let network = network();
        let way = &network.ways[0];
        assert!(!way.bridges.is_empty() && !way.tunnels.is_empty(), "{:?} and {:?}", way.bridges, way.tunnels);
        let ground = HeightField::level(1024.0, 513);
        let built = Structures::new(&network, &ground, None);
        let decks = Decks::new(&network);
        // Every triangle of asphalt, to look up how high the highest of them is at a place.
        let asphalt: Vec<[glam::Vec3; 3]> = (built.indices.chunks_exact(3))
            .map(|it| [0, 1, 2].map(|corner| &built.corners[it[corner] as usize]))
            .filter(|it| it.iter().all(|corner| corner.material == material::DECK))
            .map(|it| it.map(|corner| glam::Vec3::from(corner.position)))
            .collect();
        let drawn = |place: Vec2| {
            let heights = asphalt.iter().filter_map(|[a, b, c]| {
                let flat = |it: &glam::Vec3| vec2(it.x, it.z);
                let (ab, ac, ap) = (flat(b) - flat(a), flat(c) - flat(a), place - flat(a));
                let area = ab.perp_dot(ac);
                let (u, v) = (ap.perp_dot(ac) / area, ab.perp_dot(ap) / area);
                (area.abs() > 1e-6 && u >= -1e-3 && v >= -1e-3 && u + v <= 1.001).then_some(a.y + (b.y - a.y) * u + (c.y - a.y) * v)
            });
            heights.reduce(f32::max)
        };
        let (mut on, mut off, mut worst) = (0, 0, 0.0_f32);
        for step in 0..(way.course.length / 0.7) as usize {
            let at = way.course.at(0.7 * step as f32);
            for share in [-0.95, -0.6, -0.2, 0.0, 0.3, 0.7, 0.95] {
                let place = at.place + at.right() * share * way.half;
                match (drawn(place), decks.at(place, at.height)) {
                    (Some(drawn), Some(told)) => {
                        on += 1;
                        worst = worst.max((drawn - told).abs());
                    }
                    (None, None) => off += 1,
                    // The last step of a deck may be told a little early or late.
                    (drawn, told) => {
                        let ends = way.bridges.iter().chain(&way.tunnels).flat_map(|it| [it.start - DECK, it.end + DECK, it.start - TUNNEL_MOUTH - 0.5, it.end + TUNNEL_MOUTH + 0.5]);
                        let close = ends.map(|end| (end - 0.7 * step as f32).abs()).fold(f32::MAX, f32::min);
                        assert!(close < 1.0, "at {place} the triangles are at {drawn:?} and the deck is told at {told:?}");
                    }
                }
            }
        }
        assert!(on > 400 && off > 400, "{on} places on a deck and {off} beside them");
        assert!(worst < 0.003, "a deck is told {worst} m from where it is drawn");
        // Nothing is told for whoever is on another storey.
        let middle = way.course.at(0.5 * (way.bridges[0].start + way.bridges[0].end));
        assert!(decks.at(middle.place, middle.height - 6.0).is_none());
        assert!(decks.at(vec3(400.0, 0.0, -400.0).truncate(), 0.0).is_none());
    }
}
