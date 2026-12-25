//! Oval roundabouts: a ring of one-way road round a park, which traffic goes
//! round clockwise, as it keeps left.

use glam::{Vec2, vec2};

/// The middle of an oval ring road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oval {
    pub centre: Vec2,
    /// Half its length from west to east, and from north to south.
    pub axes: Vec2,
    /// Of its road, from edge to edge.
    pub width: f32,
}

impl Oval {
    /// Simpang Tugu Ngurah Rai in front of the airport, where the bypass passes
    /// below it: 185 by 126 m from the outside of its road, which has four lanes.
    pub const NGURAH_RAI: Self = Self {
        centre: vec2(-327.0, 1850.1),
        axes: vec2(85.25, 55.75),
        width: 14.5,
    };

    /// The middle of its road at a bearing from its centre, in degrees
    /// clockwise from north.
    pub fn at(&self, bearing: f32) -> Vec2 {
        let (sin, cos) = bearing.to_radians().sin_cos();
        self.centre + vec2(self.axes.x * sin, -self.axes.y * cos)
    }

    /// Which way leads out of it there, square to its road.
    pub fn outward(&self, bearing: f32) -> Vec2 {
        let (sin, cos) = bearing.to_radians().sin_cos();
        vec2(sin / self.axes.x, -cos / self.axes.y).normalize()
    }

    /// The bearing of a place from its centre, in degrees clockwise from north,
    /// as `at` takes it.
    pub fn bearing(&self, place: Vec2) -> f32 {
        let offset = (place - self.centre) / self.axes;
        offset.x.atan2(-offset.y).to_degrees().rem_euclid(360.0)
    }

    /// How far a place lies from its centre, where 1 is so many metres outside
    /// the middle of its road. Ovals that grow alike are close enough to those
    /// that keep their distance.
    pub fn share(&self, place: Vec2, beyond: f32) -> f32 {
        ((place - self.centre) / (self.axes + beyond)).length()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearings_go_round_clockwise_from_north() {
        let oval = Oval::NGURAH_RAI;
        let north = oval.at(0.0);
        assert!((north - (oval.centre - Vec2::Y * oval.axes.y)).length() < 1e-3);
        assert!((oval.at(90.0) - (oval.centre + Vec2::X * oval.axes.x)).length() < 1e-3);
        for bearing in [0.0, 37.0, 90.0, 181.0, 300.0] {
            let place = oval.at(bearing);
            assert!((oval.bearing(place) - bearing).abs() < 1e-2, "{bearing}");
            assert!((oval.share(place, 0.0) - 1.0).abs() < 1e-4);
            let out = oval.outward(bearing);
            assert!(oval.share(place + out, 0.0) > 1.0 && oval.share(place - out, 0.0) < 1.0);
        }
    }
}
