//! Cloth and leaves that the wind moves: flags, what hangs on a line or below an awning, and poles of bamboo
//! with all that is on them. Each corner says how far it is from what holds it, and how it is held, and
//! hung.wgsl does the rest. Whoever asks the mesh finds everything as it hangs without wind.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::mesh::{Kit, Paint};

/// How far from what holds it a corner is for each step of its number, in metres. Matches hung.wgsl, as do
/// the numbers that say how it is held.
const STEP: f32 = 0.03;
const HANGS: u8 = 1;
const FLIES: u8 = 2;
/// From this one on it is on a pole that bends, the larger the number the further.
const BENDS: u8 = 3;

/// How the cloth and the leaves that a kit makes are held, in the world.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Held {
    /// They hang from something as high as this.
    high: Option<f32>,
    /// A pole along which they are held as well, and whether it is all that holds them.
    pole: Option<Vec2>,
    flies: bool,
    /// From where to where a pole of bamboo stands that takes them along as it bends.
    bamboo: Option<[f32; 2]>,
}

impl Held {
    /// What a corner there says, in the last two numbers of its look.
    pub(crate) fn says(&self, at: Vec3) -> [u8; 2] {
        let steps = |metres: f32| (metres / STEP).round().clamp(0.0, 255.0) as u8;
        let below = self.high.map_or(0.0, |it| it - at.y);
        let beside = self.pole.map(|it| it.distance(vec2(at.x, at.z)));
        if let Some([low, high]) = self.bamboo {
            // What hangs from a pole goes along with the place that it hangs from.
            let share = (self.high.unwrap_or(at.y) - low) / (high - low);
            return [steps(below), BENDS + (252.0 * share.clamp(0.0, 1.0).powi(2)).round() as u8];
        }
        if self.flies {
            return [steps(beside.unwrap_or(0.0)), FLIES];
        }
        [steps(beside.map_or(below, |it| it.min(below))), HANGS]
    }
}

impl Kit<'_> {
    fn held_by(&mut self, held: Held) -> Kit<'_> {
        let mut kit = self.same();
        kit.held = Some(held);
        kit
    }

    /// Its cloth and its leaves hang from something as high as this.
    pub(crate) fn hanging(&mut self, high: f32) -> Kit<'_> {
        let high = self.world(Vec3::Y * high).y;
        let held = self.held.unwrap_or_default();
        self.held_by(Held { high: Some(high), ..held })
    }

    /// Its leaves are a pole of bamboo, from its foot up to that height, and what is on it.
    pub(crate) fn on_bamboo(&mut self, foot: Vec3, high: f32) -> Kit<'_> {
        let ends = [foot.y, high].map(|it| self.world(Vec3::Y * it).y);
        self.held_by(Held { bamboo: Some(ends), ..Held::default() })
    }

    /// A flag with its upper corner at that place of a pole: bands of cloth one below the other, all of them
    /// together so long and so high. The wind turns it around the pole.
    pub(crate) fn flies(&mut self, corner: Vec3, [long, high]: [f32; 2], bands: &[Paint]) {
        let pole = self.world(corner);
        // It faces the side from which the shader finds the pole again, in a mirrored kit too.
        let way = |it: Vec3| self.world(corner + it) - pole;
        let out = if way(Vec3::X).cross(Vec3::Y).dot(way(Vec3::Z)) > 0.0 { Vec3::Z } else { Vec3::NEG_Z };
        // Enough of them for its waves.
        let faces = if self.near() { [((long / 0.14) as usize).clamp(6, 28), 2] } else { [4, 1] };
        let each = high / bands.len() as f32;
        let mut kit = self.held_by(Held { pole: Some(vec2(pole.x, pole.z)), flies: true, ..Held::default() });
        for (band, &paint) in bands.iter().enumerate() {
            let at = |u: f32, v: f32| corner + vec3(long * u, -each * (band as f32 + v), 0.0);
            kit.surface(faces, vec2(long, each), &at, &|_| out, 0.95, paint);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::mesh::{Corner, Detail, Mesh, look};

    /// The corners that something makes 100 m away from the middle of the world, in a kit that is turned.
    fn made(make: impl Fn(&mut Kit<'_>)) -> Vec<Corner> {
        let mut mesh = Mesh::default();
        make(&mut Kit::new(&mut mesh, Detail::Near, vec3(100.0, 7.0, -60.0), Vec2::from_angle(0.7)));
        mesh.corners
    }

    #[test]
    fn a_flag_is_held_at_its_pole_and_free_at_its_other_end() {
        let cloth = Paint::new(look::CLOTH, [200, 30, 30]);
        let all = made(|kit| kit.flies(vec3(2.0, 5.0, 1.0), [1.2, 0.8], &[cloth, cloth]));
        assert!(all.iter().all(|it| it.look[3] == FLIES));
        // From how far it is there and from the way it faces, the shader finds the pole.
        let pole = made(|kit| _ = kit.corner(vec3(2.0, 5.0, 1.0), Vec3::Y, Vec2::ZERO, 1.0, cloth))[0].position;
        let mirrored = made(|kit| kit.facing(-1.0).flies(vec3(-2.0, 5.0, 1.0), [1.2, 0.8], &[cloth]));
        for it in all.iter().chain(&mirrored) {
            let faces = Vec3::from([0, 1, 2].map(|axis| f32::from(it.normal[axis]) / 127.0));
            let found = Vec3::from(it.position) - Vec3::Y.cross(faces) * (STEP * f32::from(it.look[2]));
            assert!(vec2(found.x - pole[0], found.z - pole[2]).length() < 0.03, "{found} instead of {pole:?}");
        }
        let [least, most] = [all.iter().map(|it| it.look[2]).min(), all.iter().map(|it| it.look[2]).max()];
        assert_eq!([least, most], [Some(0), Some(40)]);
    }

    #[test]
    fn cloth_hangs_from_its_line_and_paint_does_not_hang() {
        let all = made(|kit| {
            let mut kit = kit.hanging(2.0);
            kit.upright(vec2(0.0, 0.0), vec2(1.0, 0.0), 1.1, 2.0, [1.0; 2], Paint::new(look::CLOTH, [9; 3]));
            kit.upright(vec2(0.0, 0.0), vec2(1.0, 0.0), 1.1, 2.0, [1.0; 2], Paint::new(look::PAINT, [9; 3]).with([5, 6, 7]));
        });
        let mut cloth: Vec<_> = all[..4].iter().map(|it| [it.look[2], it.look[3]]).collect();
        cloth.sort();
        assert_eq!(cloth, [[0, HANGS], [0, HANGS], [30, HANGS], [30, HANGS]]);
        assert!(all[4..].iter().all(|it| it.look == [look::PAINT, 5, 6, 7]));
    }

    #[test]
    fn what_hangs_from_a_pole_that_bends_goes_along_with_it() {
        let leaf = Paint::new(look::LEAF, [9; 3]);
        let all = made(|kit| {
            let mut kit = kit.on_bamboo(Vec3::ZERO, 8.0);
            kit.tri([Vec3::ZERO, vec3(0.0, 4.0, 0.0), vec3(0.1, 8.0, 0.0)], Vec3::Z, 1.0, leaf);
            kit.hanging(8.0).tri([vec3(0.0, 8.0, 0.0), vec3(0.1, 8.0, 0.0), vec3(0.0, 7.1, 0.0)], Vec3::Z, 1.0, leaf);
        });
        let numbers: Vec<_> = all.iter().map(|it| [it.look[2], it.look[3]]).collect();
        assert_eq!(numbers, [[0, BENDS], [0, BENDS + 63], [0, 255], [0, 255], [0, 255], [30, 255]]);
    }
}
