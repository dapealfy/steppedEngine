//! How a phone lies in a hand. Whoever draws it needs to know that, and whoever holds it to
//! their ear.

use glam::Vec3;

use super::Bone;

/// How far the middle of a phone lies from the knuckles: towards the tips of the fingers,
/// towards the thumb, and out of the palm.
const LIES: Vec3 = Vec3::new(0.006, 0.010, 0.027);
/// How far its upper end is turned from where the fingers point towards the thumb.
const TURNED: f32 = 0.62;

/// Something in the hand of somebody who stands relaxed.
#[derive(Clone, Copy, Debug)]
pub struct InHand {
    /// The bone that carries it.
    pub bone: usize,
    pub middle: Vec3,
    /// Where its upper end points, and where its screen looks: out of the palm.
    pub up: Vec3,
    pub out: Vec3,
}

/// A phone in the left hand (0) or in the right one (1) of somebody with these bones.
pub fn phone_in_hand(bones: &[Bone], side: usize) -> Option<InHand> {
    let (name, left) = if side == 0 { ("Left", 1.0) } else { ("Right", -1.0) };
    let of = |part: &str| bones.iter().position(|it| it.name.strip_prefix(name) == Some(part));
    let (bone, hand, knuckles) = (of("Hand")?, bones[of("Hand")?].at, bones[of("Fingers")?].at);
    // Hanging hands have their palms at the thighs, and their thumbs ahead.
    let fingers = (knuckles - hand).normalize_or(Vec3::NEG_Y);
    let out = Vec3::NEG_X * left;
    let out = (out - fingers * out.dot(fingers)).normalize_or(out);
    let thumb = (Vec3::Z - fingers * fingers.z - out * out.z).normalize_or(Vec3::Z);
    let middle = knuckles + fingers * LIES.x + thumb * LIES.y + out * LIES.z;
    Some(InHand { bone, middle, up: fingers * TURNED.cos() + thumb * TURNED.sin(), out })
}
