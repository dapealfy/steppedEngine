//! How everything on wheels stands on the road, for finding cars that hover above it or
//! sink into it.

use glam::{Mat4, Quat, Vec3};
use studio_assets::cars::Class;

use crate::Play;
use crate::kinds::Kind;

/// So far ahead of its lowest point and behind it a tyre lies on the road, in metres.
const PATCH: f32 = 0.04;

/// A car or a scooter as it is drawn after the last step.
#[derive(Clone, Debug)]
pub struct Stance {
    pub key: u32,
    pub name: &'static str,
    /// Somebody of the traffic drives it along a path. The physics moves all others.
    pub led: bool,
    /// The middle of its body, which way that is up, and how fast it goes.
    pub place: Vec3,
    pub up: Vec3,
    pub speed: f32,
    /// How far the lowest point of each tyre is above what lies below it, in metres, front
    /// left first: below zero if it is in the road, and nothing where no ground is made yet.
    pub gaps: [Option<f32>; 4],
}

impl Play {
    /// How all cars and scooters stand right now.
    pub fn stances(&self) -> Vec<Stance> {
        let gaps = |kind: &Kind, now: Mat4, wheels: [(Vec3, f32, f32); 4]| {
            // Far from the player the ground and the bridges are not made, or only some of them.
            let made = self.around.is_ready(now.transform_point3(Vec3::ZERO));
            std::array::from_fn(|index| {
                let (middle, _, steered) = wheels[index];
                // A tyre is lowest in the plane that it rolls in.
                let axle = now.transform_vector3(Quat::from_rotation_y(steered) * Vec3::X).normalize_or(Vec3::X);
                let down = (Vec3::NEG_Y - axle * axle.dot(Vec3::NEG_Y)).normalize_or(Vec3::NEG_Y);
                let lowest = now.transform_point3(middle) + down * kind.radius(index);
                // It lies on the road with some of its tread, which may reach over a step.
                let tread = [-PATCH, 0.0, PATCH].map(|along| lowest + down.cross(axle) * along);
                let gaps = tread.into_iter().filter_map(|it| self.surface_below(it + Vec3::Y * 1.2)).map(|it| lowest.y - it.y);
                gaps.min_by(|a, b| a.abs().total_cmp(&b.abs())).filter(|_| made)
            })
        };
        let on_wheels = |kind: &Kind| !matches!(kind.class, Class::Boat | Class::Aircraft);
        let own = self.cars.iter().filter(|it| on_wheels(it.kind)).map(|it| {
            let (place, turn) = it.drawn(1.0);
            let now = Mat4::from_rotation_translation(turn, place);
            Stance { key: it.key, name: it.kind.name, led: false, place: it.now.0, up: it.now.1 * Vec3::Y, speed: it.speed, gaps: gaps(it.kind, now, it.wheels()) }
        });
        let led = self.traffic.iter().flat_map(|it| &it.vehicles).map(|it| {
            let (place, turn) = it.now();
            Stance { key: it.key, name: it.kind.name, led: true, place, up: turn * Vec3::Y, speed: it.speed, gaps: gaps(it.kind, it.drawn(1.0), it.wheels()) }
        });
        own.chain(led).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::ops::Range;
    use std::sync::Arc;
    use std::time::Duration;

    use glam::{Vec2, vec2, vec3};
    use studio_core::{HeightField, Id, Network, Pavement, Road, RoadKind, RoadPoint, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::car::tests::{Faults, all};
    use crate::{Controls, Land, STEP, Start};

    /// A tyre touches the road if it is no further from it than this, in metres.
    const TOUCHES: f32 = 0.02;

    /// The ground as roads shape it: as high as the middle of the nearest one and lower
    /// towards its edges, with a ditch below a bridge and a hill above a tunnel.
    fn laid(roads: &Network, size: f32, resolution: usize) -> HeightField {
        let last = (resolution - 1) as f32;
        let heights = (0..resolution * resolution).map(|index| {
            let place = (vec2((index % resolution) as f32, (index / resolution) as f32) / last - 0.5) * size;
            let near = roads.ways.iter().filter_map(|way| {
                let (along, across) = way.course.nearest(place)?;
                Some((across.abs() - way.half, way, along, across.abs().min(way.half)))
            });
            let Some((_, way, along, across)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else { return 0.0 };
            let within = |spans: &[Range<f32>]| spans.iter().any(|it| it.contains(&along));
            let road = way.course.at(along).height - 0.02 * ((across * across + 0.25).sqrt() - 0.5);
            if within(&way.bridges) {
                road - 4.0
            } else if within(&way.tunnels) {
                road + 9.0
            } else {
                road
            }
        });
        HeightField::new(size, resolution, heights.collect())
    }

    /// Roads around a block, with traffic on them: one climbs steeply and goes over a crest,
    /// one is wide and level, one crosses a bridge and one runs through a tunnel.
    fn hills() -> Play {
        let road = |id: u32, kind: RoadKind, width: f32, points: &[(f32, f32, f32, bool, bool)]| {
            let points = points.iter().map(|&(x, z, height, bridge, tunnel)| RoadPoint { place: vec2(x, z), height, bridge, tunnel });
            Road { id: Id(id), width, pavement: Some(Pavement::None), ..Road::new(kind, points.collect()) }
        };
        let roads = [
            road(1, RoadKind::Main, 7.0, &[(-110.0, -110.0, 2.0, false, false), (-20.0, -110.0, 9.5, false, false), (110.0, -110.0, 6.0, false, false)]),
            road(2, RoadKind::Street, 16.6, &[(110.0, -110.0, 6.0, false, false), (110.0, 110.0, 6.0, false, false)]),
            road(3, RoadKind::Main, 7.0, &[(110.0, 110.0, 6.0, false, false), (50.0, 110.0, 7.0, true, false), (-30.0, 110.0, 7.0, false, false), (-110.0, 110.0, 4.0, false, false)]),
            road(4, RoadKind::Main, 7.0, &[(-110.0, 110.0, 4.0, false, false), (-110.0, 60.0, 3.0, false, true), (-110.0, -20.0, 2.4, false, false), (-110.0, -110.0, 2.0, false, false)]),
        ];
        let roads = Network::new(&roads, 1024.0);
        let land = Land {
            heights: Arc::new(laid(&roads, 1024.0, 513)),
            roads: Arc::new(roads),
            settled: Arc::new(Settled::default()),
            sea: None,
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Riding { eye: vec3(0.0, 12.0, 0.0), forward: vec3(0.0, -0.4, 1.0).normalize() });
        play.bring(all(&[Class::Car, Class::Scooter]));
        play.populate(Vec::new());
        while play.status().loading {
            play.update(STEP, &Controls::default());
            std::thread::sleep(Duration::from_millis(1));
        }
        play
    }

    /// Which part of the block a place is on.
    fn part_of(place: Vec2) -> &'static str {
        match (place.x, place.y) {
            (x, z) if z < -100.0 && (-100.0..-35.0).contains(&x) => "the climb",
            (x, z) if z < -100.0 && (-32.0..-8.0).contains(&x) => "the crest",
            (x, z) if x > 100.0 && z.abs() < 95.0 => "the wide road",
            (x, z) if z > 100.0 && (-33.0..53.0).contains(&x) => "the bridge",
            (x, z) if x < -100.0 && (-24.0..64.0).contains(&z) => "the tunnel",
            _ => "between them",
        }
    }

    #[test]
    fn the_tyres_of_the_traffic_touch_the_road() {
        let mut faults = Faults::default();
        let mut play = hills();
        let (bridges, tunnels) = play.land().roads.ways.iter().fold((0, 0), |(bridges, tunnels), it| (bridges + it.bridges.len(), tunnels + it.tunnels.len()));
        assert_eq!((bridges, tunnels), (1, 1), "the block has a bridge and a tunnel");
        // For each part, how many tyres were seen there, and the lowest and the highest of them.
        let mut seen: BTreeMap<&str, (usize, f32, f32)> = BTreeMap::new();
        for step in 0..(80.0 / STEP) as usize {
            play.time += STEP;
            play.update(STEP, &Controls::default());
            if step % 5 != 0 {
                continue;
            }
            for it in play.stances().into_iter().filter(|it| it.led) {
                let part = part_of(vec2(it.place.x, it.place.z));
                for gap in it.gaps.into_iter().flatten() {
                    let so_far = seen.entry(part).or_insert((0, f32::MAX, f32::MIN));
                    *so_far = (so_far.0 + 1, so_far.1.min(gap), so_far.2.max(gap));
                    faults.unless(gap.abs() < TOUCHES, || format!("a tyre of {} is {gap} m above the road on {part}, at {}", it.name, it.place));
                }
                // A level road only falls off to its edges.
                faults.unless(part != "the wide road" || it.up.y > 0.9976, || format!("{} leans by {}° on {part}", it.name, it.up.y.acos().to_degrees()));
            }
        }
        for part in ["the climb", "the crest", "the wide road", "the bridge", "the tunnel", "between them"] {
            let (count, lowest, highest) = seen.get(part).copied().unwrap_or((0, 0.0, 0.0));
            println!("{part}: {count} tyres, from {:.1} to {:.1} mm above the road", 1000.0 * lowest, 1000.0 * highest);
            faults.unless(count > 100, || format!("only {count} tyres were seen on {part}"));
        }
    }
}
