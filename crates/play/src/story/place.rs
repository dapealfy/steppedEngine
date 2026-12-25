//! Places as the script of the film names them: in the world, or so far to the right of
//! something, above it and ahead of it.

use std::f32::consts::PI;
use std::str::FromStr;

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use serde::{Deserialize, Deserializer};

/// `"-1405 +2.2 868"` is east, the height above the ground, and south; without the `+` it is
/// the height above the sea. `"bobby.head 0.4 0.1 1.2"` is 0.4 m to the right of somebody's
/// head, 0.1 m above it and 1.2 m ahead of it. `"rafael.head>bobby.head"` stands where the
/// first one is and looks at the second one, and with `@0.5` behind that it is halfway there.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub of: Base,
    /// To the right, up and ahead, in metres.
    pub by: Vec3,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Base {
    World(Vec3),
    /// The same with a height that counts from the ground.
    Ground(Vec3),
    Named(String),
    Between(String, String, f32),
}

/// Where something is and which way it faces: z is ahead, y up and x to the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub place: Vec3,
    pub turn: Quat,
}

impl Frame {
    pub const ORIGIN: Self = Self { place: Vec3::ZERO, turn: Quat::IDENTITY };

    /// Somebody who stands there and faces a heading, clockwise from north.
    pub fn standing(place: Vec3, heading: f32) -> Self {
        Self { place, turn: Quat::from_rotation_y(PI - heading) }
    }

    /// So many metres to the right of it, above it and ahead of it.
    pub fn at(&self, by: Vec3) -> Vec3 {
        self.place + self.turn * vec3(-by.x, by.y, by.z)
    }

    /// Where something is whose place was given in this frame.
    pub fn then(&self, by: &Self) -> Self {
        Self { place: self.place + self.turn * by.place, turn: self.turn * by.turn }
    }

    /// Clockwise from north.
    pub fn heading(&self) -> f32 {
        crate::math::heading_of(self.turn * Vec3::Z)
    }

    /// The same without any lean.
    pub fn level(&self) -> Self {
        Self::standing(self.place, self.heading())
    }
}

/// Whoever knows where everything is that places are named after.
pub trait Known {
    fn find(&self, name: &str) -> Option<Frame>;
    fn ground(&self, at: Vec2) -> f32;
}

impl Place {
    /// Where that is right now. Nothing if there is no such thing.
    pub fn now(&self, known: &impl Known) -> Option<Frame> {
        let frame = match &self.of {
            Base::World(at) => Frame { place: *at, ..Frame::ORIGIN },
            Base::Ground(at) => Frame { place: at.with_y(at.y + known.ground(vec2(at.x, at.z))), ..Frame::ORIGIN },
            Base::Named(name) => known.find(name)?,
            Base::Between(from, to, share) => {
                let (from, to) = (known.find(from)?.place, known.find(to)?.place);
                let way = to - from;
                Frame { place: from.lerp(to, *share), turn: Quat::from_rotation_y(way.x.atan2(way.z)) }
            }
        };
        Some(Frame { place: frame.at(self.by), turn: frame.turn })
    }

    /// Everything that it is named after.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        let (first, second) = match &self.of {
            Base::Named(name) => (Some(name.as_str()), None),
            Base::Between(from, to, _) => (Some(from.as_str()), Some(to.as_str())),
            _ => (None, None),
        };
        first.into_iter().chain(second)
    }
}

impl FromStr for Place {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let odd = || format!("{text:?} is no place");
        let mut words = text.split_whitespace();
        let first = words.next().ok_or_else(odd)?;
        let numbers: Vec<&str> = words.collect();
        let number = |it: &str| it.parse::<f32>().map_err(|_| odd());
        if let Ok(east) = first.parse::<f32>() {
            let [high, south] = numbers[..] else { return Err(odd()) };
            let at = vec3(east, number(high)?, number(south)?);
            let of = if high.starts_with('+') { Base::Ground(at) } else { Base::World(at) };
            return Ok(Self { of, by: Vec3::ZERO });
        }
        let by = match numbers[..] {
            [] => Vec3::ZERO,
            [right, up, ahead] => vec3(number(right)?, number(up)?, number(ahead)?),
            _ => return Err(odd()),
        };
        let of = match first.split_once('>') {
            None => Base::Named(first.into()),
            Some((from, to)) => {
                let (to, share) = match to.split_once('@') {
                    Some((to, share)) => (to, number(share)?),
                    None => (to, 0.0),
                };
                Base::Between(from.into(), to.into(), share)
            }
        };
        Ok(Self { of, by })
    }
}

impl<'de> Deserialize<'de> for Place {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from)?.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Two;

    impl Known for Two {
        fn find(&self, name: &str) -> Option<Frame> {
            match name {
                // Faces east.
                "ann" => Some(Frame::standing(vec3(10.0, 1.0, 5.0), 0.5 * PI)),
                "bob" => Some(Frame::standing(vec3(10.0, 1.0, 1.0), 0.0)),
                _ => None,
            }
        }

        fn ground(&self, at: Vec2) -> f32 {
            0.1 * at.x
        }
    }

    fn place(text: &str) -> Option<Vec3> {
        text.parse::<Place>().unwrap().now(&Two).map(|it| it.place)
    }

    #[test]
    fn places_are_read_and_found() {
        assert_eq!(place("20 3.5 -7"), Some(vec3(20.0, 3.5, -7.0)));
        assert_eq!(place("20 +3.5 -7"), Some(vec3(20.0, 5.5, -7.0)));
        // Whoever faces east has the south on their right.
        let close = |a: Option<Vec3>, b: Vec3| assert!(a.unwrap().abs_diff_eq(b, 1e-4), "{a:?} and not {b:?}");
        close(place("ann 1 2 3"), vec3(13.0, 3.0, 6.0));
        close(place("bob 1 0 3"), vec3(11.0, 1.0, -2.0));
        // From one to the other, which is north.
        close(place("ann>bob 1 0 0.5"), vec3(11.0, 1.0, 4.5));
        close(place("ann>bob@0.5"), vec3(10.0, 1.0, 3.0));
        assert_eq!(place("eve"), None);
        for odd in ["", "ann 1 2", "20 3.5", "20 3.5 x", "ann>bob@half"] {
            assert!(odd.parse::<Place>().is_err(), "{odd:?}");
        }
    }
}
