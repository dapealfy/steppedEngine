//! Roadside signs derived from junctions and measured road hazards.
use crate::mesh::{Detail, Facts, Kit, Paint, look};
use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::{HeightField, Network, Pavement, right_of};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Stop,
    BendLeft,
    BendRight,
    FallingRocks,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadSign {
    pub foot: Vec3,
    pub ahead: Vec2,
    pub kind: Kind,
}

pub fn signs(network: &Network, heights: &HeightField, facts: &[Facts]) -> Vec<RoadSign> {
    let mut signs: Vec<RoadSign> = Vec::new();
    for (index, way) in network.ways.iter().enumerate() {
        if way.river || way.path || way.course.length < 35.0 {
            continue;
        }
        let mut candidates = Vec::new();
        for junction in network.junctions(index) {
            if !junction.yields
                || network
                    .signals
                    .iter()
                    .flat_map(|s| &s.approaches)
                    .any(|a| a.way == index && (a.last as f32 - junction.from as f32).abs() < 25.0)
            {
                continue;
            }
            let at = (junction.from + junction.to) as f32 * 0.5;
            if at > 18.0 {
                candidates.push((at - 12.0, true, Kind::Stop));
            }
            if !way.one_way && at + 18.0 < way.course.length {
                candidates.push((at + 12.0, false, Kind::Stop));
            }
        }
        // Sample the road ahead, rather than placing warnings on arbitrary intervals.
        let mut at = 35.0;
        while at < way.course.length - 35.0 {
            for forward in [true, false] {
                if way.one_way && !forward {
                    continue;
                }
                let dir = if forward { 1.0 } else { -1.0 };
                let here = way.course.at(at);
                let ahead = way.course.at(at + dir * 35.0);
                let a = here.ahead * dir;
                let b = ahead.ahead * dir;
                let bend = a.perp_dot(b);
                let side = -right_of(b);
                let edge = ahead.place + side * (way.half_at(at + dir * 35.0) + 2.0);
                let outer = edge + side * 12.0;
                let drop = heights.height(edge.x, edge.y) - heights.height(outer.x, outer.y);
                let kind = if drop > 7.0 {
                    Some(Kind::FallingRocks)
                } else if bend.abs() > 0.38 {
                    Some(if bend > 0.0 {
                        Kind::BendLeft
                    } else {
                        Kind::BendRight
                    })
                } else {
                    None
                };
                if let Some(kind) = kind {
                    candidates.push((at, forward, kind));
                }
            }
            at += 45.0;
        }
        for (along, forward, kind) in candidates {
            if way
                .bridges
                .iter()
                .chain(&way.tunnels)
                .any(|r| r.contains(&along))
            {
                continue;
            }
            let station = way.course.at(along);
            let ahead = station.ahead * if forward { 1.0 } else { -1.0 };
            let offset = if way.pavement == Pavement::None {
                1.15
            } else {
                0.45
            };
            let p = station.place - right_of(ahead) * (way.half_at(along) + offset);
            if network.at(p).is_some_and(|near| near.edge < 0.15) {
                continue;
            }
            if facts
                .iter()
                .flat_map(|f| &f.ways_in)
                .any(|[a, b]| vec2(a.x, a.z).lerp(vec2(b.x, b.z), 0.5).distance(p) < 3.0)
            {
                continue;
            }
            if signs
                .iter()
                .any(|s| vec2(s.foot.x, s.foot.z).distance(p) < 35.0)
            {
                continue;
            }
            let y = heights.height(p.x, p.y) + way.kerb();
            signs.push(RoadSign {
                foot: vec3(p.x, y, p.y),
                ahead,
                kind,
            });
        }
    }
    signs
}

impl Kit<'_> {
    pub fn road_sign(&mut self, sign: &RoadSign) {
        if self.detail >= Detail::Far {
            return;
        }
        let metal = Paint::new(look::PAINT, [145, 149, 145])
            .with([125, 0, 0])
            .aged(0.35);
        let white = Paint::new(look::PAINT, [242, 240, 224])
            .with([175, 2, 0])
            .aged(0.3);
        let red = Paint::new(look::PAINT, [190, 24, 19])
            .with([175, 2, 0])
            .aged(0.3);
        let yellow = Paint::new(look::PAINT, [239, 187, 24])
            .with([175, 2, 0])
            .aged(0.3);
        let black = Paint::new(look::PAINT, [22, 22, 19])
            .with([100, 2, 0])
            .aged(0.3);
        self.tube(
            &[vec3(0.0, -0.35, 0.0), vec3(0.0, 2.65, 0.0)],
            &[0.045],
            8,
            metal,
        );
        let (n, radius, rotation) = if sign.kind == Kind::Stop {
            (8, 0.40, std::f32::consts::PI / 8.0)
        } else {
            (4, 0.48, 0.0)
        };
        let outline = |r: f32, z: f32| -> Vec<Vec3> {
            (0..n)
                .map(|i| {
                    let a = rotation + i as f32 * std::f32::consts::TAU / n as f32;
                    vec3(a.cos() * r, 2.25 + a.sin() * r, z)
                })
                .collect()
        };
        self.fan(&outline(radius, 0.025), Vec3::Z, 0.95, metal);
        self.fan(
            &outline(radius, -0.025),
            Vec3::NEG_Z,
            0.95,
            if sign.kind == Kind::Stop {
                white
            } else {
                black
            },
        );
        self.fan(
            &outline(radius - 0.025, -0.028),
            Vec3::NEG_Z,
            0.95,
            if sign.kind == Kind::Stop { red } else { yellow },
        );
        let ink = if sign.kind == Kind::Stop {
            white
        } else {
            black
        };
        // Narrow strokes are raised slightly above the reflective sheeting.
        let mut stroke = |a: (f32, f32), b: (f32, f32), width: f32| {
            let a = vec2(a.0, a.1);
            let b = vec2(b.0, b.1);
            let d = (b - a).normalize_or_zero().perp() * width * 0.5;
            self.face(
                [a + d, b + d, b - d, a - d].map(|p| vec3(p.x, 2.25 + p.y, -0.032)),
                Vec3::NEG_Z,
                0.95,
                ink,
            );
        };
        match sign.kind {
            Kind::Stop => {
                // Simple block lettering remains legible without an external font atlas.
                let glyphs: &[&[(f32, f32, f32, f32)]] = &[
                    &[
                        (0., 1., 1., 1.),
                        (0., 1., 0., 0.5),
                        (0., 0.5, 1., 0.5),
                        (1., 0.5, 1., 0.),
                        (1., 0., 0., 0.),
                    ],
                    &[(0., 1., 1., 1.), (0.5, 1., 0.5, 0.)],
                    &[
                        (0., 0., 0., 1.),
                        (0., 1., 1., 1.),
                        (1., 1., 1., 0.),
                        (1., 0., 0., 0.),
                    ],
                    &[
                        (0., 0., 0., 1.),
                        (0., 1., 1., 1.),
                        (1., 1., 1., 0.5),
                        (1., 0.5, 0., 0.5),
                    ],
                ];
                for (i, g) in glyphs.iter().enumerate() {
                    for &(x, y, u, v) in *g {
                        let ox = -0.29 + i as f32 * 0.15;
                        stroke(
                            (ox + x * 0.105, -0.09 + y * 0.18),
                            (ox + u * 0.105, -0.09 + v * 0.18),
                            0.022,
                        );
                    }
                }
            }
            Kind::BendLeft | Kind::BendRight => {
                let s = if sign.kind == Kind::BendLeft {
                    -1.0
                } else {
                    1.0
                };
                stroke((0.0, -0.22), (0.0, 0.04), 0.065);
                stroke((0.0, 0.04), (s * 0.15, 0.17), 0.065);
                stroke((s * 0.15, 0.17), (s * 0.07, 0.17), 0.055);
                stroke((s * 0.15, 0.17), (s * 0.15, 0.08), 0.055);
            }
            Kind::FallingRocks => {
                stroke((-0.23, -0.20), (0.03, 0.19), 0.08);
                stroke((-0.23, -0.20), (0.24, -0.20), 0.045);
                for (x, y) in [(0.08, 0.12), (0.16, 0.02), (0.10, -0.09), (0.23, -0.10)] {
                    stroke((x, y), (x + 0.025, y + 0.01), 0.045);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::Mesh;

    #[test]
    fn each_sign_has_a_post_and_faces_in_the_drivers_direction() {
        for kind in [
            Kind::Stop,
            Kind::BendLeft,
            Kind::BendRight,
            Kind::FallingRocks,
        ] {
            let sign = RoadSign {
                foot: Vec3::ZERO,
                ahead: Vec2::Y,
                kind,
            };
            let mut mesh = Mesh::default();
            Kit::new(&mut mesh, Detail::Near, sign.foot, sign.ahead).road_sign(&sign);
            assert!(!mesh.indices.is_empty());
            assert!(mesh.corners.iter().any(|c| c.position[1] < 0.0));
            assert!(
                mesh.corners
                    .iter()
                    .any(|c| c.normal[2] < -100 && c.position[1] > 2.0)
            );
            assert!(
                mesh.corners
                    .iter()
                    .any(|c| c.normal[2] > 100 && c.position[1] > 2.0)
            );
        }
    }
}
