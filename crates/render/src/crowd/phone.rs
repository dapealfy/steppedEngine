//! The phones that people in the streets look at, talk into, and film with. A phone lies in
//! the hand of somebody who stands relaxed, and goes wherever that hand goes.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use glam::{Vec2, Vec3, vec2, vec3};
use studio_assets::crowd::{Body, Corner, InHand, LEVELS, Piece, phone_in_hand, stuff};

/// Half of how wide, how long and how thick a phone is, and how round its corners are.
const HALF: Vec3 = vec3(0.0365, 0.0755, 0.0042);
const ROUND: f32 = 0.0085;
/// Points around each corner of its outline.
const POINTS: usize = 4;

/// Adds the phones for both hands of a body to a list of corners and one of indices.
pub fn held(body: &Body, corners: &mut Vec<Corner>, indices: &mut Vec<u16>) -> Option<[Piece; 2]> {
    let hands = [phone_in_hand(&body.bones, 0)?, phone_in_hand(&body.bones, 1)?];
    Some(hands.map(|InHand { bone, middle, up, out: palm }| {
        // To the right for somebody who looks at the screen.
        let right = up.cross(palm);
        let first = corners.len() as u32;
        let from = indices.len() as u32;
        let mut add = |flat: Vec2, high: f32, normal: Vec3, front: bool| {
            let place = middle + right * flat.x + up * flat.y + palm * high;
            let normal = normal.to_array().map(|it| (it.clamp(-1.0, 1.0) * 32767.0) as i16);
            let share = |it: f32| (it.clamp(0.0, 1.0) * 65535.0) as u16;
            corners.push(Corner {
                position: place.to_array(),
                normal: [normal[0], normal[1], normal[2], i16::MAX],
                uv: [share(0.5 + 0.5 * flat.x / HALF.x), share(0.5 - 0.5 * flat.y / HALF.y)],
                bones: [bone as u8, 0, 0, 0],
                weights: [255, 0, 0, 0],
                look: [0, if front { 255 } else { 0 }, 0, stuff::PHONE],
                ..Corner::default()
            });
        };
        let outline: Vec<(Vec2, Vec2)> = (0..4 * POINTS)
            .map(|it| {
                let (corner, step) = (it / POINTS, it % POINTS);
                let way = Vec2::from_angle(corner as f32 * FRAC_PI_2 + step as f32 / (POINTS - 1) as f32 * FRAC_PI_2);
                let sign = Vec2::from_angle(corner as f32 * FRAC_PI_2 + FRAC_PI_4).map(f32::signum);
                (sign * (vec2(HALF.x, HALF.y) - ROUND) + way * ROUND, way)
            })
            .collect();
        let count = outline.len() as u16;
        outline.iter().for_each(|it| add(it.0, HALF.z, palm, true));
        outline.iter().for_each(|it| add(it.0, -HALF.z, -palm, false));
        for high in [HALF.z, -HALF.z] {
            outline.iter().for_each(|it| add(it.0, high, right * it.1.x + up * it.1.y, false));
        }
        for it in 1..count - 1 {
            indices.extend([0, it, it + 1, count, count + it + 1, count + it]);
        }
        for it in 0..count {
            let next = (it + 1) % count;
            let [a, b, c, d] = [2 * count + it, 2 * count + next, 3 * count + it, 3 * count + next];
            indices.extend([a, c, b, b, c, d]);
        }
        Piece { corners: first, levels: vec![[from, indices.len() as u32]; LEVELS] }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_assets::crowd::{Bone, Sex};

    #[test]
    fn a_phone_faces_out_of_the_palm() {
        let bone = |name: &str, at| Bone { name: name.into(), parent: None, at };
        let hand = |side: &str, x: f32| [bone(&format!("{side}Hand"), vec3(x, 0.84, 0.02)), bone(&format!("{side}Fingers"), vec3(x, 0.75, 0.03))];
        let bones = [hand("Left", 0.25), hand("Right", -0.25)].concat();
        let body = Body { sex: Sex::Male, bones, tall: 1.8, thigh: [0.1; 2], shin: [0.1; 2], wide: 0.3 };
        let (mut corners, mut indices) = (Vec::new(), Vec::new());
        let phones = held(&body, &mut corners, &mut indices).expect("both hands");
        for (phone, left) in phones.iter().zip([1.0, -1.0]) {
            let [from, to] = phone.levels[0];
            let mut middle = Vec3::ZERO;
            for it in indices[from as usize..to as usize].chunks(3) {
                let [a, b, c] = [it[0], it[1], it[2]].map(|it| corners[phone.corners as usize + usize::from(it)]);
                let [p, q, r] = [a, b, c].map(|it| Vec3::from(it.position));
                middle += (p + q + r) / (to - from) as f32;
                let normal = Vec3::from(a.normal.map(|it| f32::from(it) / 32767.0).first_chunk::<3>().copied().unwrap_or_default());
                assert!((q - p).cross(r - p).dot(normal) > 0.0, "a triangle shows its back");
                if a.look[1] == 255 {
                    assert!(normal.x * left < -0.95, "the screen faces {normal}");
                }
            }
            assert!(middle.x * left < 0.25 && middle.x * left > 0.20, "it is at {middle}");
        }
    }
}
