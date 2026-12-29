//! The helmets of all who ride scooters. scripts/props/models/helmet.py makes them, around the
//! head of the player.

use glam::{Mat4, Vec3, vec3};
use studio_town::{Mesh, Prop};

/// The middle of its foot from the bone of a head, whose own frame has z ahead and y up.
const FOOT: Vec3 = vec3(0.0, -0.0331, 0.0198);
/// The middle of its shell from there.
const MIDDLE: Vec3 = vec3(0.0, 0.118, 0.010);
/// From further away than this nobody sees it, in metres.
pub const SEEN: f32 = 110.0;
/// How large it has to be for those in the streets who have these heads. All others have too much
/// hair for one.
const SIZES: [(&str, f32); 17] = [
    ("african-f-short", 1.0),
    ("african-m-medium", 1.10),
    ("african-m-short", 1.0),
    ("eastasian-f-long", 1.05),
    ("eastasian-f-short", 1.0),
    ("eastasian-m-medium", 1.10),
    ("eastasian-m-short", 1.02),
    ("european-f-short", 1.0),
    ("european-m-medium", 1.08),
    ("european-m-short", 1.06),
    ("southasian-f-short", 1.0),
    ("southasian-m-long", 1.10),
    ("southasian-m-medium", 1.11),
    ("southasian-m-short", 1.03),
    ("southeastasian-f-short", 1.0),
    ("southeastasian-m-medium", 1.05),
    ("southeastasian-m-short", 1.0),
];

/// How large the player's has to be. The first one was made around the head that he had before:
/// his skull is wider now, and came through its shell.
pub const OWN: f32 = 1.15;

/// About the colour of those of RydeGo.
pub const ORANGE: [u8; 3] = [214, 84, 22];

/// How large one has to be for whoever is called like that: by their head first of all.
pub fn fits(name: &str) -> Option<f32> {
    SIZES.iter().find(|it| name.starts_with(it.0)).map(|it| it.1)
}

/// The frame of one on that head, so many times larger.
pub fn on(head: Mat4, size: f32) -> Mat4 {
    head * Mat4::from_translation(MIDDLE) * Mat4::from_scale(Vec3::splat(size)) * Mat4::from_translation(-MIDDLE)
}

/// One on a head, which was somewhere else in the frame before. It is the orange one of RydeGo if
/// it has no colour of its own.
pub fn add(mesh: &mut Mesh, colour: Option<[u8; 3]>, [now, before]: [Mat4; 2]) {
    let foot = Mat4::from_translation(FOOT);
    mesh.prop_dyed(Prop::Helmet, now * foot, before * foot, colour);
}

/// How far something is from the middle of the room for a head in the player's, as a part of how
/// far its lining is. The shader of people presses his hair into that room, see `HAT` in
/// people.wgsl.
#[cfg(test)]
pub fn fills(at: Vec3) -> f32 {
    ((at - MIDDLE) / (OWN * vec3(0.101, 0.118, 0.120))).length()
}

/// How large one has to be whose shell covers something of a head, if it should cover that at all:
/// above the brows, and behind the opening for the face. The shape is that of `shell` in
/// helmet.py, a little squarer than a ball, with nearly straight walls below its middle.
#[cfg(test)]
pub fn covers(at: Vec3) -> Option<f32> {
    let off = ((at - MIDDLE) / vec3(0.1285, 0.146, 0.147)).abs();
    let aside = (at.x - MIDDLE.x).atan2(at.z - MIDDLE.z).abs();
    let around = (off.x.powf(2.15) + off.z.powf(2.15)).powf(1.0 / 2.15);
    let size = if at.y > MIDDLE.y { (around.powf(2.12) + off.y.powf(2.12)).powf(1.0 / 2.12) } else { around / (1.0 - 0.2 * off.y * off.y) };
    (at.y > 0.172 || at.y > 0.02 && aside > 1.22).then_some(size)
}
