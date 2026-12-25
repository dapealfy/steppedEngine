//! Split the traffic network at the two pins, including on dead ends.
//! Walking follows the same road centres but can go against traffic.
use super::roads::{Junctions, is_open};
use crate::autopilot::{self, Route};
use crate::Play;
use glam::Vec2;
use std::{cmp::Reverse, collections::BinaryHeap};
use studio_core::{Id, Network, RoadKind};

pub struct Directions {
    pub line: Vec<Vec2>,
    pub metres: f32,
    /// Distance, instruction and road after the first turn.
    pub turn: Option<(f32, &'static str, Id)>,
    /// The same for the autopilot.
    pub route: Route,
}

#[derive(Clone, Copy)]
struct Leg {
    way: usize,
    from: f32,
    to: f32,
    end: usize,
}

impl Play {
    pub fn directions(&self, target: Vec2) -> Option<Directions> {
        let status = self.status();
        let height = self
            .driving
            .map_or(self.person.feet.y, |i| self.cars[i].shown(0.0).0.y);
        route(
            &self.land().roads,
            &self.traffic.as_ref()?.junctions,
            status.place,
            height,
            target,
            status.driving,
        )
    }

    /// How far that is by road.
    pub(crate) fn metres_between(&self, from: glam::Vec3, to: Vec2) -> Option<f32> {
        let junctions = &self.traffic.as_ref()?.junctions;
        route(&self.land().roads, junctions, Vec2::new(from.x, from.z), from.y, to, true).map(|it| it.metres)
    }

    /// The way along the roads from a place to another one, wherever anybody is.
    pub fn way_by_road(&self, from: Vec2, to: Vec2) -> Option<Directions> {
        let junctions = &self.traffic.as_ref()?.junctions;
        route(&self.land().roads, junctions, from, self.land().ground(from), to, true)
    }

    /// Where somebody can stop who drives as close as possible to a place anywhere, and on which
    /// road that is: not on a motorway, on a bridge or in a tunnel.
    pub(crate) fn closest_stop(&self, place: Vec2) -> Option<(Id, Vec2)> {
        let open = self.land().roads.ways.iter().filter(|it| is_open(it) && it.kind != RoadKind::Highway);
        let points = open.filter_map(|it| {
            let (along, across) = it.course.nearest(place)?;
            let lies = |stretch: &std::ops::Range<f32>| stretch.contains(&along);
            (!it.bridges.iter().chain(&it.tunnels).any(lies)).then(|| (across.abs(), it, along))
        });
        let (_, way, along) = points.min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((way.id, way.course.at(along).place))
    }

    /// The corners of the land on which there are roads.
    pub(crate) fn streets_within(&self) -> Option<[Vec2; 2]> {
        let ends = self.land().roads.ways.iter().filter(|it| is_open(it)).flat_map(|it| [0.0, it.course.length].map(|along| it.course.at(along).place));
        ends.fold(None, |all: Option<[Vec2; 2]>, it| Some(all.map_or([it, it], |[low, high]| [low.min(it), high.max(it)])))
    }

    /// The way that somebody drives from one place to another.
    pub(crate) fn way_between(&self, from: glam::Vec3, to: Vec2) -> Option<Route> {
        let junctions = &self.traffic.as_ref()?.junctions;
        route(&self.land().roads, junctions, Vec2::new(from.x, from.z), from.y, to, true).map(|it| it.route)
    }
}

fn snap(roads: &Network, point: Vec2, height: Option<f32>) -> Option<(usize, f32)> {
    roads
        .ways
        .iter()
        .enumerate()
        .filter(|(_, w)| is_open(w))
        .filter_map(|(i, w)| {
            let (along, offset) = w.course.nearest(point)?;
            let level = height.map_or(0., |h| (w.course.at(along).height - h).abs());
            Some((i, along, offset.abs() + 2. * level))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(i, d, _)| (i, d))
}

fn route(
    roads: &Network,
    junctions: &Junctions,
    start: Vec2,
    height: f32,
    target: Vec2,
    driving: bool,
) -> Option<Directions> {
    let pins = [
        snap(roads, start, Some(height))?,
        snap(roads, target, None)?,
    ];
    let source = junctions.nodes.len();
    let goal = source + 1;
    let mut graph = vec![Vec::new(); goal + 1];
    for (way, meetings) in junctions.ways.iter().enumerate() {
        let mut stops: Vec<_> = meetings
            .iter()
            .map(|m| ((m.from + m.to) * 0.5, m.node))
            .collect();
        for (k, &(i, d)) in pins.iter().enumerate() {
            if i == way {
                stops.push((d, source + k));
            }
        }
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in stops.windows(2) {
            let ((from, a), (to, b)) = (pair[0], pair[1]);
            graph[a].push(Leg {
                way,
                from,
                to,
                end: b,
            });
            if !driving || !roads.ways[way].one_way || from == to {
                graph[b].push(Leg {
                    way,
                    from: to,
                    to: from,
                    end: a,
                });
            }
        }
    }
    // Dijkstra with centimetre costs so heap ordering is exact.
    let mut best = vec![u64::MAX; graph.len()];
    let mut prev = vec![None; graph.len()];
    let mut queue = BinaryHeap::from([Reverse((0, source))]);
    best[source] = 0;
    while let Some(Reverse((cost, node))) = queue.pop() {
        if node == goal {
            break;
        }
        if cost > best[node] {
            continue;
        }
        for &leg in &graph[node] {
            let next = cost + ((leg.to - leg.from).abs() * 100.).round() as u64;
            if next < best[leg.end] {
                prev[leg.end] = Some((node, leg));
                best[leg.end] = next;
                queue.push(Reverse((next, leg.end)));
            }
        }
    }
    let mut legs = Vec::new();
    let mut node = goal;
    while node != source {
        let (parent, leg) = prev[node]?;
        legs.push(leg);
        node = parent;
    }
    let mut line = Vec::new();
    let mut metres = 0.;
    let mut turn = None;
    let mut incoming: Option<Vec2> = None;
    legs.reverse();
    // Junctions on the same road don't end a part of it.
    let mut parts: Vec<autopilot::Leg> = Vec::new();
    for leg in legs.iter().filter(|it| (it.to - it.from).abs() > 0.01) {
        let on = |it: &&mut autopilot::Leg| it.way == leg.way && it.to == leg.from && (it.to >= it.from) == (leg.to >= leg.from);
        match parts.last_mut().filter(on) {
            Some(last) => last.to = leg.to,
            None => parts.push(autopilot::Leg { way: leg.way, from: leg.from, to: leg.to }),
        }
    }
    for leg in legs {
        let way = &roads.ways[leg.way];
        let delta = leg.to - leg.from;
        let direction = delta.signum();
        if delta.abs() > 0.1 {
            let out = way.course.at(leg.from).ahead * direction;
            if let Some(enter) = incoming
                && turn.is_none()
            {
                let angle = enter.perp_dot(out).atan2(enter.dot(out)).to_degrees();
                if angle.abs() > 30. {
                    let text = if angle.abs() > 150. {
                        "Turn around"
                    } else if angle > 0. {
                        "Turn right"
                    } else {
                        "Turn left"
                    };
                    turn = Some((metres, text, way.id));
                }
            }
            incoming = Some(way.course.at(leg.to).ahead * direction);
        }
        let count = (delta.abs() / 5.).ceil().max(1.) as usize;
        for i in 0..=count {
            let p = way
                .course
                .at(leg.from + delta * (i as f32 / count as f32))
                .place;
            if let Some(&last) = line.last() {
                metres += p.distance(last);
            }
            line.push(p);
        }
    }
    Some(Directions { line, metres, turn, route: Route { legs: parts } })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use studio_core::{Road, RoadKind, RoadPoint, Scene};
    fn street(a: Vec2, b: Vec2) -> Road {
        Road::new(
            RoadKind::Street,
            vec![RoadPoint::new(a, 0.), RoadPoint::new(b, 0.)],
        )
    }
    #[test]
    fn ramp_is_one_way_only_for_drivers() {
        let end = Vec2::X * 100.;
        let mut road = street(Vec2::ZERO, end);
        road.kind = RoadKind::Highway;
        road.width = 8.;
        road.one_way = true;
        let net = Network::new(&[road], 1024.);
        let j = Junctions::of(&net);
        assert!(route(&net, &j, end, 0., Vec2::ZERO, true).is_none());
        assert!(route(&net, &j, end, 0., Vec2::ZERO, false).is_some());
        assert_eq!(
            route(&net, &j, Vec2::ZERO, 0., end, true).unwrap().metres,
            100.
        );
    }
    #[test]
    fn right_turn_and_disconnected_destination() {
        let x = Vec2::X * 100.;
        let y = Vec2::Y * 100.;
        let net = Network::new(
            &[
                street(-x, x),
                street(-y, y),
                street(-x + 2. * y, x + 2. * y),
            ],
            1024.,
        );
        let j = Junctions::of(&net);
        let path = route(&net, &j, -x, 0., y, true).unwrap();
        assert_eq!(path.turn.unwrap().1, "Turn right");
        assert!((path.metres - 200.).abs() < 5.);
        assert!(route(&net, &j, -x, 0., 2. * y, true).is_none());
    }
    #[test]
    fn the_way_north_is_one_line_to_drive_along() {
        let net = Network::of(&Scene::island());
        let from_town = route(&net, &Junctions::of(&net), Vec2::new(-1381.33, 897.28), 11.3, Vec2::new(1075.0, -2249.2), true);
        let way = from_town.expect("there is a way to the harbour in the north").route;
        let whole = way.total();
        assert!((6500.0..8000.0).contains(&whole), "{whole} m");
        let at = |left: f32| way.before_end(&net, left).expect("it is on a road");
        let mut last = at(whole);
        for step in 1..(whole / 10.0) as u32 {
            let here = at(whole - 10.0 * step as f32);
            let (goes, turns) = (here.0.distance(last.0), crate::math::turn_between(here.1, last.1).abs());
            // Around a corner from lane to lane it is shorter or longer than along the middle.
            assert!((3.0..19.0).contains(&goes), "{goes} m at {}", here.0);
            assert!(turns < 1.9, "it turns by {turns} at {}", here.0);
            last = here;
        }
        assert!(last.0.distance(Vec3::new(1075.0, 9.4, -2249.2)) < 25.0, "it ends at {}", last.0);
    }
    #[test]
    fn airport_to_gwk() {
        let net = Network::of(&Scene::island());
        let j = Junctions::of(&net);
        let path = route(
            &net,
            &j,
            Vec2::new(-878., 1742.),
            12.,
            Vec2::new(-303., 2588.),
            true,
        )
        .unwrap();
        assert!(path.metres > 850. && path.turn.is_some());
    }
}
