//! Rivers and waterfalls, as plain data. A river carves its bed into the
//! ground, and a waterfall cuts a cliff with a pool at its foot.

use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

use crate::{Course, Id, Setting, Unit};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct River {
    pub id: Id,
    pub name: String,
    pub visible: bool,
    /// From bank to bank where it begins, and where it ends, in metres.
    pub widths: [f32; 2],
    /// Of the water in the middle of its bed, in metres.
    pub depth: f32,
    /// Its heights are those of the water, which never runs uphill.
    pub points: Vec<RiverPoint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RiverPoint {
    pub place: Vec2,
    /// Of the water, in metres above zero.
    pub height: f32,
}

impl River {
    pub const MAX_POINTS: usize = 2000;

    pub fn new(points: Vec<RiverPoint>) -> Self {
        Self {
            id: Id::default(),
            name: "River".into(),
            visible: true,
            widths: [4.0, 14.0],
            depth: 1.6,
            points,
        }
    }

    pub fn course(&self) -> Course {
        let points = self.points.iter().map(|point| (point.place, point.height));
        Course::through(&points.collect::<Vec<_>>())
    }

    /// Its width so far along its course, of so many metres.
    pub fn width_at(&self, along: f32, length: f32) -> f32 {
        let share = (along / length.max(1.0)).clamp(0.0, 1.0);
        // Rivers grow fast at first, and then more slowly.
        self.widths[0] + (self.widths[1] - self.widths[0]) * share.sqrt()
    }

    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        let [first, last] = &mut self.widths;
        vec![
            Setting::new(
                "Width at the source",
                Unit::Metres,
                1.0..=200.0,
                first,
                "From bank to bank where it begins",
            ),
            Setting::new(
                "Width at the mouth",
                Unit::Metres,
                1.0..=200.0,
                last,
                "From bank to bank where it ends",
            ),
            Setting::new(
                "Depth",
                Unit::Metres,
                0.2..=12.0,
                &mut self.depth,
                "Of the water in the middle of its bed",
            ),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waterfall {
    pub id: Id,
    pub name: String,
    pub visible: bool,
    /// The middle of its lip.
    pub lip: Vec2,
    /// Height of the water at the lip.
    pub top: f32,
    /// Compass bearing of the way it falls, in degrees.
    pub bearing: f32,
    /// How far it falls, in metres.
    pub height: f32,
    pub width: f32,
    /// From 0 for a thin veil to 1 for a torrent.
    pub flow: f32,
    /// How much it breaks up as it falls, from 0 to 1.
    pub turbulence: f32,
}

impl Waterfall {
    pub fn new(lip: Vec2, top: f32, bearing: f32) -> Self {
        Self {
            id: Id::default(),
            name: "Waterfall".into(),
            visible: true,
            lip,
            top,
            bearing,
            height: 25.0,
            width: 8.0,
            flow: 0.5,
            turbulence: 0.5,
        }
    }

    /// Which way the water leaves the lip.
    pub fn ahead(&self) -> Vec2 {
        let angle = self.bearing.to_radians();
        vec2(angle.sin(), -angle.cos())
    }

    /// How fast the water leaves the lip, in metres a second.
    pub fn speed(&self) -> f32 {
        1.2 + 2.6 * self.flow
    }

    /// How far from the lip the water meets the pool, in metres.
    pub fn reach(&self) -> f32 {
        self.speed() * (2.0 * self.height / 9.81).sqrt()
    }

    /// The middle of the pool at its foot, and the radius of the pool.
    pub fn pool(&self) -> (Vec2, f32) {
        let radius = (0.5 * self.width + 0.3 * self.height).clamp(4.0, 40.0);
        (
            self.lip + self.ahead() * (self.reach() + 0.45 * radius),
            radius,
        )
    }

    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        vec![
            Setting::new(
                "Height",
                Unit::Metres,
                2.0..=150.0,
                &mut self.height,
                "How far it falls",
            ),
            Setting::new(
                "Width",
                Unit::Metres,
                1.0..=80.0,
                &mut self.width,
                "Of the water at the lip",
            ),
            Setting::new(
                "Flow",
                Unit::Share,
                0.0..=1.0,
                &mut self.flow,
                "From a thin veil to a torrent",
            ),
            Setting::new(
                "Turbulence",
                Unit::Share,
                0.0..=1.0,
                &mut self.turbulence,
                "How much it breaks up as it falls",
            ),
            Setting::new(
                "Bearing",
                Unit::Degrees,
                0.0..=360.0,
                &mut self.bearing,
                "Compass bearing of the way it falls",
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_water_of_a_fall_lands_in_its_pool() {
        let fall = Waterfall::new(Vec2::ZERO, 50.0, 180.0);
        assert!(fall.ahead().abs_diff_eq(Vec2::Y, 1e-6), "south is +z");
        let (middle, radius) = fall.pool();
        let landing = fall.ahead() * fall.reach();
        assert!(landing.distance(middle) < radius);
        let river = River::new(vec![]);
        assert_eq!(river.width_at(0.0, 100.0), 4.0);
        assert_eq!(river.width_at(100.0, 100.0), 14.0);
    }
}
