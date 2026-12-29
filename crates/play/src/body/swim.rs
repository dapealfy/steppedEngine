//! How he swims. Nobody was filmed at it for his bones, so each stroke is worked out after how
//! people swim. He treads water where he stays, his hands sculling and his legs going round. He
//! swims a breast stroke with his head up where he goes calmly: pull, kick and glide. And he
//! crawls where he hurries: arm after arm, with a roll of the shoulders and a flutter of the legs.
//! The capsule that the water carries stays upright below him. His chin lies on the surface while
//! he treads water, and his back while he swims.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3, vec3};
use studio_assets::people::Joint;

use super::Body;
use crate::STEP;
use crate::door::ease;
use crate::math::smoothing;
use crate::person::{Person, STROKES};

/// Strokes in a second while he treads water, swims calmly and crawls.
const RATES: [f32; 3] = [0.85, 0.74, 0.92];
/// How far ahead he lies in each of them, in radians, how far below the surface his hips are
/// then, and how far behind the capsule, in metres.
const LIES: [f32; 3] = [0.16, 1.12, 1.36];
const DEEP: [f32; 3] = [0.61, 0.30, 0.22];
const BEHIND: [f32; 3] = [0.0, 0.34, 0.40];
/// How far ahead of upright he holds his head, in radians: his face stays out of the water.
const FACES: [f32; 3] = [0.03, 0.42, 0.62];
/// Seconds in which he lies down on the water, or stands up out of it.
const TIPS: f32 = 0.14;

/// Where a hand or a foot is, where its elbow or knee points, and how it is turned.
#[derive(Clone, Copy)]
struct Limb {
    at: Vec3,
    pole: Vec3,
    turn: Quat,
}

impl Limb {
    fn mix(self, other: Self, share: f32) -> Self {
        Self { at: self.at.lerp(other.at, share), pole: self.pole.lerp(other.pole, share), turn: self.turn.slerp(other.turn, share) }
    }
}

/// A place on a way through some places, each with the share of the stroke at which he is there.
fn along(way: &[(f32, Vec3)], at: f32) -> Vec3 {
    let next = way.iter().position(|it| it.0 > at).unwrap_or(way.len() - 1).max(1);
    let (from, to) = (way[next - 1], way[next]);
    let share = ((at - from.0) / (to.0 - from.0).max(1e-4)).clamp(0.0, 1.0);
    from.1.lerp(to.1, share * share * (3.0 - 2.0 * share))
}

/// From 0 to 1 and back between two shares of a stroke.
fn bump(at: f32, from: f32, to: f32) -> f32 {
    let middle = 0.5 * (from + to);
    ease(from, middle, at) * (1.0 - ease(middle, to, at))
}

impl Body {
    /// How hard his arms and legs beat the water right now, from 0 to 1.
    pub(crate) fn beats(&self) -> f32 {
        let (goes, hurries) = self.strokes;
        let pulls = bump(self.stroke, 0.18, 0.56).max(bump(self.stroke, 0.62, 0.9));
        self.afloat * (0.2 + 0.3 * goes * pulls + 0.5 * hurries)
    }

    /// Lets the water carry him, as far as it does: the bones that `placed` has on his feet go
    /// over into those of somebody who swims.
    pub(super) fn float(&mut self, person: &Person, placed: &mut [Joint]) {
        self.afloat += (f32::from(person.swims) - self.afloat) * smoothing(STEP, TIPS);
        if self.afloat < 1e-3 {
            (self.afloat, self.strokes) = (0.0, (0.0, 0.0));
            return;
        }
        let goes = (person.pace / STROKES.0).clamp(0.0, 1.0);
        let hurries = ((person.pace - STROKES.0) / (STROKES.1 - STROKES.0)).clamp(0.0, 1.0);
        self.strokes.0 += (goes - self.strokes.0) * smoothing(STEP, 0.3);
        self.strokes.1 += (hurries - self.strokes.1) * smoothing(STEP, 0.3);
        let (goes, hurries) = self.strokes;
        let mix = |it: [f32; 3]| it[0] + (it[1] - it[0]) * goes + (it[2] - it[1]) * hurries;
        self.stroke = (self.stroke + mix(RATES) * STEP).fract();
        let Some(swims) = self.swims(mix(LIES), mix(DEEP), mix(BEHIND), mix(FACES)) else { return };
        for (own, theirs) in placed.iter_mut().zip(swims) {
            *own = Joint { turn: own.turn.slerp(theirs.turn, self.afloat), place: own.place.lerp(theirs.place, self.afloat) };
        }
    }

    /// All his bones while he swims: he lies so far ahead, with his hips so far below the surface
    /// and behind the capsule, and holds his head like that.
    fn swims(&self, lie: f32, deep: f32, behind: f32, faces: f32) -> Option<Vec<Joint>> {
        let upper = self.upper.as_ref()?;
        let (at, (goes, hurries)) = (self.stroke, self.strokes);
        let calm = goes * (1.0 - hurries);
        // He comes up for air as he pulls, and rolls onto the side of the arm that reaches ahead.
        let rises = calm * bump(at, 0.34, 0.68);
        let roll = -0.42 * hurries * (TAU * at).sin();
        let lie = lie - 0.13 * rises;
        let hips = vec3(0.0, self.wet - deep + 0.03 * rises, -behind);
        let chest = Quat::from_rotation_x(lie) * Quat::from_rotation_y(roll);
        let head = Quat::from_rotation_y(-0.5 * roll) * Quat::from_rotation_x(faces - 0.1 * rises);
        let mut pose = self.bowed(upper, hips, [Quat::from_rotation_x(0.96 * lie), chest, head]);
        let placed = self.standing(&pose);
        let shoulders = 0.5 * (placed[upper.arms[0][0]].place + placed[upper.arms[1][0]].place);
        for side in 0..2 {
            let left = [1.0, -1.0][side];
            let own = |x: f32, y: f32, z: f32| vec3(left * x, y, z);
            // Treading water: the hands scull out and in below the surface, the legs go round.
            let swing = TAU * at;
            let round = swing + if side == 0 { 0.0 } else { PI };
            let treads = [
                Limb {
                    at: shoulders + own(0.36 + 0.10 * swing.sin(), -0.20 + 0.03 * (2.0 * swing).sin(), 0.20 + 0.07 * swing.cos()),
                    pole: own(0.9, -0.5, -0.3),
                    turn: self.palm(side, own(0.35, -0.1, 1.0), Vec3::NEG_Y),
                },
                Limb {
                    at: hips + own(0.16 + 0.05 * round.cos(), -0.76 + 0.07 * round.sin(), 0.04 + 0.13 * (round + 1.2).sin()),
                    pole: own(0.3, 0.1, 1.0),
                    turn: Quat::from_rotation_x(0.55 + 0.2 * round.sin()),
                },
            ];
            // The breast stroke: out, round and in below the chest, then ahead again and glide;
            // the heels come up as the hands go ahead, and the legs kick out and close.
            let pulls = bump(at, 0.2, 0.58);
            let kicks = bump(at, 0.48, 0.82);
            let hand = [
                (0.0, own(0.07, -0.05, 0.60)),
                (0.18, own(0.07, -0.05, 0.60)),
                (0.40, own(0.50, -0.11, 0.36)),
                (0.54, own(0.24, -0.30, 0.10)),
                (0.64, own(0.09, -0.17, 0.20)),
                (0.84, own(0.07, -0.05, 0.60)),
                (1.0, own(0.07, -0.05, 0.60)),
            ];
            let foot = [
                (0.0, own(0.10, -0.20, -0.80)),
                (0.46, own(0.10, -0.20, -0.80)),
                (0.66, own(0.22, -0.24, -0.26)),
                (0.74, own(0.42, -0.30, -0.52)),
                (0.86, own(0.10, -0.20, -0.80)),
                (1.0, own(0.10, -0.20, -0.80)),
            ];
            let pointed = Quat::from_rotation_x(lie + 0.95);
            let breast = [
                Limb {
                    at: shoulders + along(&hand, at),
                    pole: own(0.9, -0.45, -0.25),
                    turn: self.palm(side, own(0.5 * pulls, -0.3 * pulls, 1.0 - 0.4 * pulls), own(0.3 * pulls, 0.5 * pulls - 1.0, -0.8 * pulls)),
                },
                Limb {
                    at: hips + along(&foot, at),
                    pole: own(0.8, -0.7, 0.4),
                    turn: pointed.slerp(Quat::from_rotation_y(0.7 * left) * Quat::from_rotation_x(lie + 0.1), kicks),
                },
            ];
            // The crawl: in ahead, down and back below him to his thigh, out and over the water
            // with the elbow up, while the other arm does the first half of it.
            let own_at = (at + 0.5 * side as f32).fract();
            let over = ease(0.46, 0.60, own_at) * (1.0 - ease(0.90, 1.0, own_at));
            let hand = [
                (0.0, own(0.20, -0.05, 0.60)),
                (0.12, own(0.17, -0.32, 0.42)),
                (0.32, own(0.15, -0.46, 0.06)),
                (0.50, own(0.27, -0.30, -0.40)),
                (0.58, own(0.34, 0.00, -0.34)),
                (0.80, own(0.46, 0.17, 0.10)),
                (1.0, own(0.20, -0.05, 0.60)),
            ];
            let flutter = 3.0 * TAU * at + if side == 0 { 0.0 } else { PI };
            let crawl = [
                Limb {
                    at: shoulders + along(&hand, own_at),
                    pole: own(0.8, 0.3, -0.4).lerp(own(0.5, 1.0, -0.3), over),
                    turn: self.palm(side, vec3(0.0, -0.4, 1.0), vec3(0.0, -0.7, -0.7)),
                },
                Limb { at: hips + own(0.09, -0.19 + 0.11 * flutter.sin(), -0.80), pole: own(0.2, -1.0, 0.4), turn: pointed },
            ];
            let [arm, leg] = [0, 1].map(|limb| treads[limb].mix(breast[limb], goes).mix(crawl[limb], hurries));
            upper.reach(&mut pose, &placed, self.feet[side].leg(), leg.at, leg.pole, Some(leg.turn));
            upper.lay(&mut pose, &placed, upper.arms[side], arm.at, arm.pole, (arm.turn, 0.8));
        }
        Some(self.standing(&pose))
    }
}
