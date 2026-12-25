//! Rendered walls, and what rain, steam and feet leave on them in the course of years.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Detail, Kit, Paint};

/// Dirty water that ran down a wall: where it comes from, how wide and how long it is, and how
/// dark, up to 1. It spreads and fades on its way.
#[derive(Clone, Copy)]
pub(super) struct Run {
    pub from: Vec2,
    pub wide: f32,
    pub long: f32,
    pub dark: f32,
}

impl Run {
    pub fn new(from: Vec2, wide: f32, long: f32, dark: f32) -> Self {
        Self { from, wide, long, dark }
    }

    fn at(&self, place: Vec2) -> f32 {
        let down = (self.from.y - place.y) / self.long;
        if !(0.0..1.0).contains(&down) {
            return 0.0;
        }
        let aside = (place.x - self.from.x) / (self.wide * (0.5 + 0.3 * down));
        self.dark * (1.0 - down).sqrt() * (1.0 - aside * aside).max(0.0)
    }
}

/// A rendered wall along x whose front looks to -z. Its pieces fit together, whatever is left out
/// between them.
#[derive(Clone, Copy)]
pub(super) struct Rendered<'a> {
    pub paint: Paint,
    /// Where the ground meets it, and where it ends.
    pub foot: f32,
    pub top: f32,
    pub runs: &'a [Run],
}

impl Rendered<'_> {
    /// Adds the part of it between two places: its left, its lower, its right and its upper edge.
    pub fn piece(&self, wall: &mut Kit<'_>, [left, low, right, high]: [f32; 4]) {
        let step = match wall.detail {
            Detail::Near => 0.25,
            Detail::Middle => 0.5,
            _ => return wall.upright(vec2(left, 0.0), vec2(right, 0.0), low, high, [0.85, 1.0], self.paint),
        };
        let count = |long: f32| (long / step).ceil().max(1.0) as u32;
        let (across, up) = (count(right - left), count(high - low));
        let mut corners = Vec::with_capacity(((across + 1) * (up + 1)) as usize);
        for row in 0..=up {
            for column in 0..=across {
                let share = vec2(column as f32 / across as f32, row as f32 / up as f32);
                corners.push(self.corner(wall, vec2(left, low) + share * vec2(right - left, high - low)));
            }
        }
        for row in 0..up {
            for column in 0..across {
                let a = (row * (across + 1) + column) as usize;
                let (b, c, d) = (a + 1, a + across as usize + 1, a + across as usize + 2);
                wall.triangle([corners[a], corners[b], corners[d]]);
                wall.triangle([corners[a], corners[d], corners[c]]);
            }
        }
    }

    fn corner(&self, wall: &mut Kit<'_>, at: Vec2) -> u32 {
        let dirt = self.dirt(at);
        let paint = self.paint.shaded(1.0 - 0.3 * dirt).aged(self.paint.age + (1.0 - self.paint.age) * dirt);
        wall.corner(vec3(at.x, at.y, 0.0), Vec3::NEG_Z, vec2(at.x, -at.y), 1.0 - 0.3 * dirt, paint)
    }

    /// How dirty it is there, from 0 to 1.
    fn dirt(&self, at: Vec2) -> f32 {
        let run = self.runs.iter().map(|it| it.at(at)).fold(0.0, f32::max);
        // Rain splashes up from the ground, and drips from the upper edge.
        let splashes = 1.0 - (at.y - self.foot) / (0.55 + 0.25 * uneven(at.x));
        let drips = 0.8 - (self.top - at.y) / (0.7 + 0.5 * uneven(1.7 * at.x + 9.0));
        run.max(splashes).max(drips).clamp(0.0, 1.0)
    }
}

/// Somewhere between -1 and 1, and different every few metres.
fn uneven(x: f32) -> f32 {
    0.5 * (1.9 * x).sin() + 0.3 * (4.3 * x + 1.0).sin() + 0.2 * (9.1 * x + 2.0).sin()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Mesh, look};

    #[test]
    fn a_wall_is_clean_except_where_water_runs_down() {
        let runs = [Run::new(vec2(2.0, 5.0), 0.6, 2.0, 0.9)];
        let wall = Rendered { paint: Paint::new(look::PLASTER, [150, 144, 132]).aged(0.4), foot: 0.0, top: 7.0, runs: &runs };
        assert!(wall.dirt(vec2(2.0, 4.8)) > 0.8 && wall.dirt(vec2(2.0, 3.2)) < 0.6);
        assert!(wall.dirt(vec2(2.0, 5.2)) == 0.0 && wall.dirt(vec2(4.0, 4.0)) == 0.0);
        assert!(wall.dirt(vec2(4.0, 0.0)) == 1.0 && wall.dirt(vec2(4.0, 7.0)) > 0.7);
    }

    #[test]
    fn the_pieces_of_a_wall_are_coarser_from_further_away_and_face_the_front() {
        let wall = Rendered { paint: Paint::new(look::PLASTER, [150, 144, 132]), foot: 0.0, top: 7.0, runs: &[] };
        let made = |detail| {
            let mut mesh = Mesh::default();
            wall.piece(&mut Kit::new(&mut mesh, detail, Vec3::ZERO, vec2(0.0, 1.0)), [-3.0, 0.0, 9.0, 7.0]);
            mesh
        };
        let counts = [Detail::Near, Detail::Middle, Detail::Far].map(|it| made(it).triangles());
        assert!(counts[0] > 3 * counts[1] && counts[1] > 3 * counts[2] && counts[2] == 2, "{counts:?}");
        let front = made(Detail::Far).corners[0].normal;
        assert!(made(Detail::Near).corners.iter().all(|it| it.normal[..3] == front[..3]));
    }
}
