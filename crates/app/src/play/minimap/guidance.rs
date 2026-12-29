use super::{Projection, chart};
use egui::{Context, Painter, Shape, Stroke};
use glam::Vec2;
use studio_core::Scene;
use studio_play::{Directions, Play};

#[derive(Default)]
pub(super) struct Gps {
    pub(super) target: Option<Vec2>,
    last: Option<(Vec2, bool)>,
    path: Option<Directions>,
    /// Too close for the road to be of any use.
    near: bool,
    arrived_until: f64,
}

/// What to do next, in two lines, and how far it is in all.
pub(super) struct Advice {
    pub title: String,
    pub detail: String,
    pub left: Option<String>,
}

fn distance(m: f32) -> String {
    if m >= 1000. {
        format!("{:.1} km", m / 1000.)
    } else {
        format!("{m:.0} m")
    }
}

impl Gps {
    pub fn set(&mut self, pin: Vec2) {
        *self = Self {
            target: Some(pin),
            ..Self::default()
        };
    }

    /// Notices that the player has arrived, finds the way anew after they have
    /// moved, and says what to do next.
    pub fn follow(&mut self, ctx: &Context, scene: &Scene, play: &Play) -> Option<Advice> {
        let now = ctx.input(|i| i.time);
        let status = play.status();
        let at = status.place;
        let Some(pin) = self.target else {
            return (self.arrived_until > now).then(|| Advice {
                title: "Arrived".into(),
                detail: "You are there".into(),
                left: None,
            });
        };
        let direct = pin.distance(at);
        if direct < if status.driving { 14. } else { 5. } {
            *self = Self {
                arrived_until: now + 3.,
                ..Self::default()
            };
            ctx.request_repaint();
            return None;
        }
        // Re-snap after moving, including after a missed turn or changing vehicles.
        if self.last.is_none_or(|(p, car)| {
            car != status.driving || p.distance(at) > if car { 6. } else { 2. }
        }) {
            self.path = play.directions(pin);
            self.last = Some((at, status.driving));
        }
        let mut title = "No road route".to_owned();
        let mut detail = "Head straight there".to_owned();
        let mut left = direct;
        self.near = false;
        if let Some(path) = &self.path {
            let first = path.line[0];
            let tail = *path.line.last().unwrap();
            let access = first.distance(at);
            let walk = tail.distance(pin);
            left = access + path.metres + walk;
            detail = "Follow the route".into();
            if direct < access.max(walk) || path.metres < 8. {
                title = "Near destination".into();
                detail = "Just ahead".into();
                left = direct;
                self.near = true;
            } else if access > 18. {
                title = format!("Join road · {}", distance(access));
            } else if status.driving
                && path
                    .line
                    .iter()
                    .find(|p| p.distance(first) > 5.0)
                    .is_some_and(|p| {
                        (*p - first)
                            .normalize()
                            .dot(Vec2::new(status.heading.sin(), -status.heading.cos()))
                            < -0.65
                    })
            {
                title = "Turn around safely".into();
            } else if let Some((m, instruction, id)) = path.turn {
                title = format!("{instruction} · {}", distance(m));
                if let Some(road) = scene.roads.iter().find(|r| r.id == id) {
                    detail = road.name.replacen("Jalan ", "Jl. ", 1);
                }
            } else {
                title = "Continue ahead".into();
            }
        }
        Some(Advice { title, detail, left: Some(distance(left)) })
    }

    /// The way on the map: solid along roads, and dotted where there is none.
    pub fn route(&self, painter: &Painter, map: &Projection, at: Vec2) {
        let Some(pin) = self.target else { return };
        let mut tail = at;
        if let Some(path) = &self.path {
            let first = path.line[0];
            way(painter, map, &path.line);
            dotted(painter, map, at, first);
            if !self.near {
                tail = *path.line.last().unwrap();
            }
        }
        dotted(painter, map, tail, pin);
    }
}

/// A way along roads.
pub(super) fn way(painter: &Painter, map: &Projection, line: &[Vec2]) {
    let Some(&first) = line.first() else { return };
    // Points that are not far apart, as a leaning map needs them, to tell what is in view. The way
    // may leave that and come back.
    let mut points = vec![first];
    for pair in rounded(line, 9.0).windows(2) {
        let steps = (pair[0].distance(pair[1]) / 30.0).ceil().max(1.0) as usize;
        points.extend((1..=steps).map(|i| pair[0].lerp(pair[1], i as f32 / steps as f32)));
    }
    let seen: Vec<&[Vec2]> = points.split(|it| !map.visible(*it, 40.0)).filter(|it| it.len() > 1).collect();
    for (wider, colour) in [(1.4, map.inks.way_side), (0.0, map.inks.way)] {
        for piece in &seen {
            chart::ribbon(painter, map, piece, 2.6, 5.0 * map.fine, wider * map.fine, colour);
        }
    }
}

/// The same line with its sharp corners rounded off, as far as `radius` from them.
fn rounded(line: &[Vec2], radius: f32) -> Vec<Vec2> {
    let mut points = line.to_vec();
    // Two points on one spot would keep a corner sharp.
    points.dedup_by(|next, last| next.distance(*last) < 1.5);
    let mut round = vec![points[0]];
    for trio in points.windows(3) {
        let corner = trio[1];
        let toward = |it: Vec2| corner + (it - corner).clamp_length_max(radius.min(0.5 * it.distance(corner)));
        let (from, until) = (toward(trio[0]), toward(trio[2]));
        round.extend((0..=4).map(|step| {
            let share = step as f32 / 4.0;
            from.lerp(corner, share).lerp(corner.lerp(until, share), share)
        }));
    }
    round.extend(points.get(1..).and_then(|it| it.last()));
    round
}

/// The way on foot to or from the road.
pub(super) fn dotted(painter: &Painter, map: &Projection, from: Vec2, to: Vec2) {
    let Some(ends) = map.clip(from, to).map(|it| it.map(|end| map.at(end))) else { return };
    painter.extend(Shape::dashed_line(&ends, Stroke::new(3., map.inks.dotted), 3., 4.));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_corner_of_the_way_is_rounded_and_its_ends_stay() {
        let line = [Vec2::ZERO, Vec2::new(40.0, 0.0), Vec2::new(40.3, 0.0), Vec2::new(40.0, 30.0)];
        let round = rounded(&line, 9.0);
        assert_eq!((round[0], *round.last().unwrap()), (line[0], line[3]));
        // Nothing comes right to the corner, or turns by much at once.
        assert!(round.iter().all(|it| it.distance(line[1]) > 2.0));
        for trio in round.windows(3) {
            assert!((trio[1] - trio[0]).normalize().dot((trio[2] - trio[1]).normalize()) > 0.6);
        }
        assert_eq!(rounded(&line[..1], 9.0), [Vec2::ZERO]);
        assert_eq!(rounded(&line[..2], 9.0), line[..2]);
    }
}
