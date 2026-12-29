//! Skin as a model generator leaves it is crumpled: low rolls across a forehead and a cheek, a
//! centimetre apart, which light from the side turns into stripes. Here the way that skin faces
//! is evened out over such a distance, and how open to the light it is. Folds stay as sharp as
//! they are: whatever faces another way than a place does not count for it.

use std::collections::HashMap;

use glam::Vec3;

/// How far around a place the skin is looked at, in metres, and how fast that counts less.
const REACH: f32 = 0.0125;
const NEAR: f32 = 0.005;
/// Skin that faces this many radians away counts for little, and beyond the cosine not at all.
const ALIKE: f32 = 0.42;
const OPPOSITE: f32 = 0.35;
/// How open two places are may differ by so much.
const AS_OPEN: f32 = 0.18;
/// Once is not enough for rolls that are as wide as the reach.
const ROUNDS: usize = 3;

/// The way each place of some skin faces, and how open it is, once they are evened out.
pub(super) fn evened(places: &[Vec3], normals: &[Vec3], open: &[f32]) -> Vec<(Vec3, f32)> {
    let cell = |at: Vec3| (at / REACH).floor().as_ivec3().to_array();
    let mut cells: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for (index, &at) in places.iter().enumerate() {
        cells.entry(cell(at)).or_default().push(index as u32);
    }
    let mut now: Vec<(Vec3, f32)> = normals.iter().copied().zip(open.iter().copied()).collect();
    for _ in 0..ROUNDS {
        let before = now.clone();
        for (index, &at) in places.iter().enumerate() {
            let (faces, own) = before[index];
            let [x, y, z] = cell(at);
            let (mut way, mut light, mut sum) = (Vec3::ZERO, 0.0, 0.0);
            let around = (-1..=1).flat_map(|i| (-1..=1).flat_map(move |j| (-1..=1).map(move |k| [x + i, y + j, z + k])));
            for other in around.filter_map(|it| cells.get(&it)).flatten().map(|&it| it as usize) {
                let far = places[other].distance_squared(at);
                let (there, as_open) = before[other];
                let same = faces.dot(there);
                if far > REACH * REACH || same < OPPOSITE {
                    continue;
                }
                // For small angles, twice what is missing of the cosine is the square of the angle.
                let much = (-0.5 * far / (NEAR * NEAR) - (1.0 - same).max(0.0) / (ALIKE * ALIKE)).exp();
                way += much * there;
                let much = much * (-0.5 * ((as_open - own) / AS_OPEN).powi(2)).exp();
                light += much * as_open;
                sum += much;
            }
            now[index] = (way.normalize_or(faces), if sum > 0.0 { light / sum } else { own });
        }
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    /// A sheet of skin, a millimetre between its places, which faces as `faces` says for each.
    fn sheet(faces: impl Fn(f32, f32) -> Vec3) -> (Vec<Vec3>, Vec<Vec3>) {
        let places: Vec<Vec3> = (0..60 * 60).map(|it| vec3((it % 60) as f32, (it / 60) as f32, 0.0) * 0.001).collect();
        let normals = places.iter().map(|it| faces(it.x, it.y).normalize()).collect();
        (places, normals)
    }

    #[test]
    fn rolls_go_and_folds_stay() {
        // Rolls every 12 mm that lean a quarter of a radian to each side.
        let (places, normals) = sheet(|_, y| vec3(0.0, 0.26 * (y * 524.0).sin(), 1.0));
        let open = vec![0.9; places.len()];
        let even = evened(&places, &normals, &open);
        let middle = |it: &&Vec3| (0.02..0.04).contains(&it.x) && (0.02..0.04).contains(&it.y);
        let most = places.iter().zip(&even).filter(|(at, _)| middle(at)).map(|(_, it)| it.0.angle_between(Vec3::Z)).fold(0.0, f32::max);
        assert!(most < 0.05, "the rolls still lean by {most}");
        assert!(even.iter().all(|it| (it.1 - 0.9).abs() < 1e-4));
        // Two sides of a fold, a right angle between them.
        let (places, normals) = sheet(|x, _| if x < 0.03 { vec3(-1.0, 0.0, 1.0) } else { vec3(1.0, 0.0, 1.0) });
        let even = evened(&places, &normals, &open);
        let most = normals.iter().zip(&even).map(|(was, it)| it.0.angle_between(*was)).fold(0.0, f32::max);
        assert!(most < 0.02, "a fold got round by {most}");
    }

    #[test]
    fn a_curve_keeps_its_shape() {
        // A cheek: a ball of 5 cm, of which the sheet is a cap.
        let (places, normals) = sheet(|x, y| vec3(x - 0.03, y - 0.03, 0.05));
        let even = evened(&places, &normals, &vec![1.0; places.len()]);
        let middle = |it: &&Vec3| (0.015..0.045).contains(&it.x) && (0.015..0.045).contains(&it.y);
        let most = places.iter().zip(normals.iter().zip(&even)).filter(|(at, _)| middle(at)).map(|(_, (was, it))| it.0.angle_between(*was));
        let most = most.fold(0.0, f32::max);
        assert!(most < 0.03, "a curve is off by {most}");
    }
}
