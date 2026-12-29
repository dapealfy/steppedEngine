//! Lamps: what sheds light on its surroundings once the sun is gone. Buildings and roads
//! bring theirs with them, and what moves tells the renderer about its own.

use glam::{Vec3, vec3};

/// Something that shines on what is around it. The lamp itself, its bulb or its glass, is
/// not drawn. It throws no shadows, so its light goes through walls: its reach should end
/// where they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub place: Vec3,
    /// Linear, and how bright it is: one of the colours below, times 1 for a candle on a
    /// table, 3 for a bulb in a room, 6 for a shop window and 12 for a street lamp.
    pub colour: Vec3,
    /// So many metres away from it nothing is left of its light. A quarter of that away it
    /// has half of its brightness.
    pub reach: f32,
    /// Which way it shines, and how far to every side of that, in radians, unless it does
    /// all around.
    pub cone: Option<(Vec3, f32)>,
    /// When it comes on as night falls, from 0 for the first ones to 1 for the last, or
    /// [`Lamp::ALWAYS`].
    pub starts: f32,
    /// When it goes out late at night, from 0 for the first ones to 1 for the last. From
    /// there on it burns until the morning.
    pub ends: f32,
    /// How much haze shines around it, from 0, if nobody sees the lamp itself, to 1.
    pub haze: f32,
}

impl Lamp {
    /// Bulbs, lanterns and old street lamps.
    pub const WARM: Vec3 = vec3(1.0, 0.62, 0.30);
    /// Tubes in kitchens and shops, and new street lamps.
    pub const WHITE: Vec3 = vec3(0.86, 0.94, 1.0);

    /// By day as well, as in a hall without windows, though it looks dim next to daylight.
    pub const ALWAYS: f32 = -1.0;
    /// The same for rooms as full of light as shops, where eyes get used to it: as bright on
    /// the screen at noon as at night.
    pub const STEADY: f32 = -2.0;
    /// As [`Lamp::ALWAYS`], for one that flashes: it throws no shadows, whose maps would have to
    /// be drawn anew with every flash.
    pub const FLASHES: f32 = -0.5;

    /// The cone of a lamp on a pole: a pool of light on the street, and hardly any on roofs.
    pub const DOWN: (Vec3, f32) = (Vec3::NEG_Y, 1.35);

    /// One that shines all around, from dusk on.
    pub fn new(place: Vec3, colour: Vec3, reach: f32) -> Self {
        Self { place, colour, reach, cone: None, starts: 0.0, ends: 1.0, haze: 0.5 }
    }
}
