//! How he lies, sits and stands on a surfboard. Nobody was filmed at it for his bones, so it is worked out
//! after how people surf: he lies on his belly with his chest up and pulls himself on with one arm after the
//! other, sits astride while he waits, pushes himself up and brings both feet under him in one go, and
//! rides with his left foot ahead, low, with his arms out, leaning into every turn. What pulls at him says
//! how far he leans, as it does in the sea.
//!
//! All places are in the frame of the board: z points to its nose, y up from its deck and x to its left. The
//! origin is the middle of its lower side.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, vec3};
use studio_assets::people::{Joint, Posture};
use studio_town::surfboard::{WIDE, deck};

use super::Body;
use super::act::Acted;
use super::seat::UpperBody;
use crate::door::ease;

/// Where his hips are along the board while he lies on it, sits and stands, and where his feet are then, the
/// left one ahead, in metres.
const LIES: f32 = -0.30;
const SITS: f32 = -0.20;
const RIDES: f32 = -0.13;
pub(crate) const FEET: [f32; 2] = [0.25, -0.50];
/// How high his hips are above the deck while he rides, and how much lower he crouches.
const HIGH: f32 = 0.79;
const LOW: f32 = 0.35;
/// From his hips to between his shoulders, in metres.
const TRUNK: [f32; 2] = [0.22, 0.26];
/// The board under his arm: where its middle is while he stands upright, and how it is turned.
const HELD: Vec3 = vec3(-0.292, 1.000, 0.06);
const NOSE_UP: f32 = -0.13;

/// What he does on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Aboard {
    /// How far he has sat up, and how far he has got to his feet, from 0 to 1.
    pub sits: f32,
    pub stands: f32,
    /// Where his arms are in a stroke, from 0 to 1, and how much he paddles.
    pub stroke: f32,
    pub paddles: f32,
    /// He holds on to it with both hands, to go under a wave.
    pub ducks: f32,
    /// How deep he crouches on his feet, up to 1. Below 0 he stands taller than usual.
    pub low: f32,
    /// Which way he has to lean to stay on it: to its left and ahead for every metre up.
    pub tilt: Vec2,
    /// How hard he turns, from -1 for the left to 1.
    pub turns: f32,
    /// A hand is in the wave beside him: 1 for one on his left, -1 for one on his right.
    pub drags: f32,
    /// He holds on to its edge, in the air.
    pub grabs: f32,
    /// He is about to fall off it: his arms go around.
    pub shakes: f32,
    /// Where he looks: so far to the left of its nose and up, in radians.
    pub looks: Vec2,
    /// For what never stays quite the same, in seconds.
    pub time: f32,
}

impl Aboard {
    /// How he is on it between two steps.
    pub fn between(was: &Self, is: &Self, share: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        // A stroke begins again and again.
        let next = is.stroke + if is.stroke < was.stroke - 0.5 { 1.0 } else { 0.0 };
        Self {
            sits: mix(was.sits, is.sits),
            stands: mix(was.stands, is.stands),
            stroke: mix(was.stroke, next).fract(),
            paddles: mix(was.paddles, is.paddles),
            ducks: mix(was.ducks, is.ducks),
            low: mix(was.low, is.low),
            tilt: was.tilt.lerp(is.tilt, share),
            turns: mix(was.turns, is.turns),
            drags: mix(was.drags, is.drags),
            grabs: mix(was.grabs, is.grabs),
            shakes: mix(was.shakes, is.shakes),
            looks: was.looks.lerp(is.looks, share),
            time: mix(was.time, is.time),
        }
    }
}

/// Where a hand or a foot is, which way its elbow or knee points, how it is turned and how much of that
/// matters.
#[derive(Clone, Copy)]
struct Limb {
    at: Vec3,
    pole: Vec3,
    turn: Quat,
    share: f32,
}

/// All of him: his hips, how his hips, his chest and his head are turned, his feet and his hands.
#[derive(Clone, Copy)]
struct Shape {
    hips: Vec3,
    trunk: [Quat; 3],
    feet: [Limb; 2],
    hands: [Limb; 2],
}

impl Limb {
    fn mix(self, other: Self, share: f32) -> Self {
        Self {
            at: self.at.lerp(other.at, share),
            pole: self.pole.lerp(other.pole, share),
            turn: self.turn.slerp(other.turn, share),
            share: self.share + (other.share - self.share) * share,
        }
    }
}

impl Shape {
    fn mix(self, other: Self, share: f32) -> Self {
        if share <= 0.0 {
            return self;
        }
        let two = |a: [Limb; 2], b: [Limb; 2]| [a[0].mix(b[0], share), a[1].mix(b[1], share)];
        Self {
            hips: self.hips.lerp(other.hips, share),
            trunk: [0, 1, 2].map(|it| self.trunk[it].slerp(other.trunk[it], share)),
            feet: two(self.feet, other.feet),
            hands: two(self.hands, other.hands),
        }
    }
}

/// Between his shoulders, about: the hands follow from that.
fn shoulders(hips: Vec3, [pelvis, chest, _]: [Quat; 3]) -> Vec3 {
    hips + pelvis.slerp(chest, 0.45) * Vec3::Y * TRUNK[0] + chest * Vec3::Y * TRUNK[1]
}

fn ahead(angle: f32) -> Quat {
    Quat::from_rotation_x(angle)
}

fn left(angle: f32) -> Quat {
    Quat::from_rotation_y(angle)
}

/// A place on a way through some places, each with the share at which he is there.
fn along(way: &[(f32, Vec3)], at: f32) -> Vec3 {
    let next = way.iter().position(|it| it.0 > at).unwrap_or(way.len() - 1).max(1);
    let (from, to) = (way[next - 1], way[next]);
    let share = ((at - from.0) / (to.0 - from.0).max(1e-4)).clamp(0.0, 1.0);
    from.1.lerp(to.1, share * share * (3.0 - 2.0 * share))
}

/// Something that goes back and forth and never quite repeats itself, from -1 to 1.
fn sways(time: f32, which: f32) -> f32 {
    0.55 * (1.31 * time + 2.1 * which).sin() + 0.45 * (2.17 * time + 4.7 * which).sin()
}

impl Body {
    /// How he is on his board, whose own frame is `now`. Until `blend` is 1, something is left of how he
    /// swam or stood before, where his frame was `standing`.
    pub(crate) fn surfs(&self, it: &Aboard, now: Mat4, standing: Mat4, blend: f32) -> Option<Acted> {
        Some(self.acts(self.aboard(it)?, now, standing, blend))
    }

    /// Where the board is that he carries under his right arm, while his bones are there.
    pub(crate) fn board_under_arm(&self, joints: Option<&[Joint]>) -> Option<Mat4> {
        let back = self.back(joints.unwrap_or(&self.shown[1]))?;
        // It stands on its edge, with its deck to him, and does not bow as far as his chest does.
        let (_, turn, place) = back.to_scale_rotation_translation();
        let ahead = (turn * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let level = Quat::from_rotation_y(ahead.x.atan2(ahead.z));
        let turn = level.slerp(turn, 0.35);
        // His chest is where it is, however far he bows: count from there.
        let chest = place + back.transform_vector3(Vec3::Y * 1.25);
        let held = Quat::from_rotation_x(NOSE_UP) * Quat::from_rotation_z(-FRAC_PI_2);
        Some(Mat4::from_rotation_translation(turn * held, chest + turn * (HELD - Vec3::Y * 1.25)))
    }

    /// The ankle that the leash hangs on, while his bones are there, and which way his shin goes up from it.
    pub(crate) fn ankle(&self, joints: &[Joint]) -> Option<(Vec3, Vec3)> {
        let [_, knee, ankle] = self.feet[1].leg();
        let (knee, ankle) = (joints.get(knee)?.place, joints.get(ankle)?.place);
        let up = (knee - ankle).normalize_or(Vec3::Y);
        Some((ankle + up * 0.055, up))
    }

    /// Lays his right arm around the board that he carries, as far as `share` says.
    pub(super) fn hugs(&self, pose: &mut Posture, placed: &[Joint], share: f32) {
        let (Some(upper), Some(board)) = (&self.upper, self.board_under_arm(Some(placed))) else { return };
        // Over its outer side, with the fingers below its lower edge, close to where it is widest.
        let own = |at: Vec3| board.transform_point3(at);
        let way = |it: Vec3| board.transform_vector3(it);
        let wrist = own(vec3(0.115, -0.030, 0.03));
        let hand = self.palm(1, way(vec3(1.0, 0.10, 0.12)), way(vec3(0.25, 1.0, 0.0)));
        let mut far = pose.clone();
        let placed = upper.shrugs(&mut far, placed, 1, wrist);
        upper.lay(&mut far, &placed, upper.arms[1], wrist, way(vec3(-0.1, -1.0, -0.75)), (hand, 0.9));
        for (now, there) in pose.turns.iter_mut().zip(&far.turns) {
            *now = now.slerp(*there, share).normalize();
        }
    }

    fn aboard(&self, it: &Aboard) -> Option<Posture> {
        let upper = self.upper.as_ref()?;
        let mut shape = self.lying(it);
        if it.sits > 0.0 {
            shape = shape.mix(self.sitting(it), ease(0.0, 1.0, it.sits));
        }
        if it.stands > 0.0 {
            // He pushes himself up, brings his feet under him and rises.
            let (pushes, lands, rises) = (ease(0.0, 0.36, it.stands), ease(0.28, 0.66, it.stands), ease(0.58, 1.0, it.stands));
            shape = shape.mix(self.pushing(), pushes);
            if lands > 0.0 {
                shape = shape.mix(self.landing(upper), lands);
                // Both of them are in the air for a moment.
                shape.feet.iter_mut().for_each(|it| it.at.y += 0.07 * (PI * lands).sin());
            }
            if rises > 0.0 {
                shape = shape.mix(self.riding(upper, it), rises);
            }
        }
        Some(self.shaped(upper, &shape))
    }

    fn shaped(&self, upper: &UpperBody, it: &Shape) -> Posture {
        let mut pose = self.bowed(upper, it.hips, it.trunk);
        let placed = self.standing(&pose);
        for side in 0..2 {
            let leg = it.feet[side];
            upper.reach(&mut pose, &placed, self.feet[side].leg(), leg.at, leg.pole, Some(leg.turn));
            let arm = it.hands[side];
            upper.lay(&mut pose, &placed, upper.arms[side], arm.at, arm.pole, (arm.turn, arm.share));
        }
        self.limits.hold(&mut pose.turns);
        pose
    }

    /// On his belly: his hands on the deck beside his chest, pulling, or around its edges.
    fn lying(&self, it: &Aboard) -> Shape {
        let swing = TAU * it.stroke;
        let (pulls, ducks) = (it.paddles * (1.0 - it.ducks), it.ducks);
        // He rolls a little onto the side of the arm that pulls.
        let roll = Quat::from_rotation_z(0.15 * pulls * swing.sin());
        let breath = 0.02 * (1.7 * it.time).sin();
        let hips = vec3(0.0, deck(LIES) + 0.112, LIES);
        let (chest, head) = (1.13 + 0.05 * pulls + 0.27 * ducks + breath, 0.24 + 0.95 * ducks);
        let trunk = [roll.slerp(Quat::IDENTITY, 0.5) * ahead(1.53), roll * ahead(chest), left(0.8 * it.looks.x) * ahead(head - 0.6 * it.looks.y)];
        let middle = shoulders(hips, trunk);
        let feet = [0, 1].map(|side| {
            let own = |x: f32, y: f32, z: f32| vec3([x, -x][side], y, z);
            // His legs go up and down a little against his arms.
            let flutter = 0.05 * pulls * (2.0 * swing + [0.0, 3.1][side]).sin();
            Limb {
                at: hips + own(0.082, 0.012 + flutter.max(0.0), -0.850),
                pole: own(0.25, -1.0, 0.1),
                turn: ahead(FRAC_PI_2 + 0.90),
                share: 1.0,
            }
        });
        let hands = [0, 1].map(|side| {
            let own = |x: f32, y: f32, z: f32| vec3([x, -x][side], y, z);
            let rests = Limb {
                at: own(0.205, deck(0.24) + 0.035, 0.24),
                pole: own(0.8, 0.35, -0.7),
                turn: self.palm(side, own(-0.25, -0.05, 1.0), Vec3::NEG_Y),
                share: 1.0,
            };
            // In ahead of the rail, down and back beside it, out at his hip and over the water.
            let at = (it.stroke + 0.5 * side as f32).fract();
            let over = ease(0.50, 0.62, at) * (1.0 - ease(0.90, 1.0, at));
            let way = [
                (0.0, own(0.27, -0.13, 0.50)),
                (0.12, own(0.33, -0.34, 0.36)),
                (0.30, own(0.37, -0.47, 0.03)),
                (0.48, own(0.38, -0.32, -0.34)),
                (0.58, own(0.41, -0.05, -0.36)),
                (0.80, own(0.47, 0.12, 0.10)),
                (1.0, own(0.27, -0.13, 0.50)),
            ];
            let paddles = Limb {
                at: middle + along(&way, at),
                pole: own(0.9, 0.10, -0.35).lerp(own(0.7, 1.0, -0.3), over),
                turn: self.palm(side, vec3(0.0, -0.55, 1.0).lerp(vec3(0.0, -1.0, 0.1), ease(0.05, 0.25, at) * (1.0 - over)), vec3(0.0, -0.5, -0.9)),
                share: 0.85,
            };
            let holds = Limb {
                at: own(WIDE + 0.005, deck(0.27) + 0.03, 0.27),
                pole: own(0.7, 0.6, -0.5),
                turn: self.palm(side, own(-0.15, -0.55, 0.85), own(-1.0, -0.35, 0.0)),
                share: 1.0,
            };
            rests.mix(paddles, pulls).mix(holds, ducks)
        });
        Shape { hips, trunk, feet, hands }
    }

    /// Astride it, with his legs in the water on both sides and his hands on his thighs.
    fn sitting(&self, it: &Aboard) -> Shape {
        let sway = sways(it.time, 0.3);
        let hips = vec3(0.012 * sway, deck(SITS) + 0.105, SITS);
        let trunk = [
            Quat::from_rotation_z(-0.03 * sway) * ahead(-0.08),
            left(0.38 * it.looks.x) * Quat::from_rotation_z(0.03 * sway) * ahead(0.20 + 0.02 * (1.6 * it.time).sin()),
            left(it.looks.x) * ahead(0.06 - it.looks.y),
        ];
        let feet = [0, 1].map(|side| {
            let own = |x: f32, y: f32, z: f32| vec3([x, -x][side], y, z);
            // They keep going round, to keep him where he is.
            let round = 1.9 * it.time + 2.6 * side as f32;
            Limb {
                at: own(0.385 + 0.03 * round.cos(), -0.47 + 0.03 * round.sin(), 0.13 + 0.06 * round.sin()),
                pole: own(0.75, 0.75, 1.0),
                turn: left([0.25, -0.25][side]) * ahead(0.45 + 0.12 * round.cos()),
                share: 1.0,
            }
        });
        let hands = [0, 1].map(|side| {
            let own = |x: f32, y: f32, z: f32| vec3([x, -x][side], y, z);
            Limb {
                at: own(0.205, deck(0.0) + 0.215, 0.115 + 0.01 * sway),
                pole: own(1.0, -0.15, -0.55),
                turn: self.palm(side, own(-0.30, -0.28, 1.0), own(0.0, -1.0, -0.25)),
                share: 1.0,
            }
        });
        Shape { hips, trunk, feet, hands }
    }

    /// On his hands, with his arms stretched and only his toes at the tail.
    fn pushing(&self) -> Shape {
        let hips = vec3(0.0, deck(LIES) + 0.35, LIES - 0.06);
        let trunk = [ahead(1.32), ahead(1.02), ahead(0.30)];
        let feet = [0, 1].map(|side| {
            let own = |x: f32, y: f32, z: f32| vec3([x, -x][side], y, z);
            Limb { at: own(0.10, deck(-0.95) + 0.155, -1.00), pole: own(0.25, -0.8, 0.55), turn: ahead(0.95), share: 1.0 }
        });
        let hands = [0, 1].map(|side| {
            let own = |x: f32, y: f32, z: f32| vec3([x, -x][side], y, z);
            Limb {
                at: own(0.215, deck(0.20) + 0.045, 0.17),
                pole: own(0.8, 0.1, -0.8),
                turn: self.palm(side, own(-0.1, 0.0, 1.0), Vec3::NEG_Y),
                share: 1.0,
            }
        });
        Shape { hips, trunk, feet, hands }
    }

    /// Both feet on the deck, one hand still close to it.
    fn landing(&self, upper: &UpperBody) -> Shape {
        let hips = vec3(0.07, deck(RIDES) + 0.48, RIDES - 0.05);
        let trunk = [left(-0.72) * ahead(0.42), left(-0.50) * ahead(0.95), left(-0.12) * ahead(0.22)];
        let hands = [
            Limb { at: vec3(0.06, deck(0.42) + 0.30, 0.52), pole: vec3(0.8, -0.2, -0.5), turn: self.palm(0, vec3(-0.2, -0.2, 1.0), Vec3::NEG_Y), share: 0.8 },
            Limb { at: vec3(-0.27, deck(0.12) + 0.14, 0.10), pole: vec3(0.5, 0.2, -0.9), turn: self.palm(1, vec3(-0.2, -0.3, 1.0), Vec3::NEG_Y), share: 0.9 },
        ];
        Shape { hips, trunk, feet: self.stance(upper), hands }
    }

    /// Where his feet are while he rides: across the board, the back one over the fins.
    fn stance(&self, upper: &UpperBody) -> [Limb; 2] {
        let sole = upper.rest(self.feet[0].leg()[2]).place.y;
        let foot = |x: f32, z: f32, yaw: f32, pole: Vec3| Limb { at: vec3(x, deck(z) + sole + 0.004, z), pole, turn: left(yaw), share: 1.0 };
        [
            foot(0.055, FEET[0], -1.08, vec3(-0.80, 0.25, 0.62)),
            foot(0.070, FEET[1], -1.58, vec3(-1.0, 0.25, 0.12)),
        ]
    }

    /// On his feet, sideways, his left foot ahead.
    fn riding(&self, upper: &UpperBody, it: &Aboard) -> Shape {
        let low = it.low.clamp(-0.3, 1.0);
        let up = vec3(it.tilt.x.clamp(-0.9, 0.9), 1.0, it.tilt.y.clamp(-0.6, 0.6)).normalize();
        let tilt = Quat::from_rotation_arc(Vec3::Y, up);
        let sway = [0.0, 1.0, 2.0].map(|which| sways(it.time, which) + 1.6 * it.shakes * (9.0 * it.time + 2.0 * which).sin());
        // He sits back over his heels as he bends his knees, and his chest comes ahead over his toes.
        let foot = vec3(0.0, deck(RIDES), RIDES);
        let high = HIGH - LOW * low.max(0.0) - 0.20 * low.min(0.0) + 0.012 * sway[0];
        let hips = foot + up * high + tilt * vec3(0.050 + 0.10 * low.max(0.0), 0.0, 0.01 * sway[1]);
        let bends = 0.27 + 0.52 * low.max(0.0) + 0.10 * it.turns.abs();
        // His shoulders lead every turn, and his eyes are there first.
        let twist = -0.42 * it.turns;
        let trunk = [
            tilt * left(-1.02 + 0.25 * twist) * ahead(0.45 * bends),
            tilt * left(-0.70 + twist + 0.03 * sway[2]) * ahead(bends),
            Quat::IDENTITY.slerp(tilt, 0.5) * left((it.looks.x - 0.10).clamp(-1.75, 0.55)) * ahead(0.12 - it.looks.y),
        ];
        let middle = shoulders(hips, trunk);
        let arms = tilt * left(twist);
        let around = 0.16 * it.shakes;
        let turned = it.turns.abs();
        let mut hands = [
            Limb {
                at: middle + arms * vec3(-0.17 + 0.02 * sway[1], -0.25 + 0.03 * sway[0] + around * sway[2] - 0.05 * low.max(0.0), 0.46),
                pole: arms * vec3(0.35, -1.0, -0.15),
                turn: self.palm(0, arms * vec3(-0.30, -0.10, 1.0), arms * vec3(-0.25, -1.0, 0.0)),
                share: 0.8,
            },
            Limb {
                at: middle + arms * vec3(-0.20, -0.14 + 0.10 * turned + 0.03 * sway[2] + around * sway[1], -0.45 + 0.02 * sway[0]),
                pole: arms * vec3(0.90, -0.55, 0.0),
                turn: self.palm(1, arms * vec3(-0.55, 0.05, -0.85), arms * vec3(0.0, -1.0, -0.1)),
                share: 0.8,
            },
        ];
        if it.drags != 0.0 {
            // The hand that is closer to the wave lies in it.
            let side = usize::from(it.drags < 0.0);
            let far = [1.0, -1.0][side];
            let there = Limb {
                at: middle + vec3(0.40 * far, 0.02, [0.20, -0.22][side]),
                pole: vec3(0.2 * far, -0.8, -0.6),
                turn: self.palm(side, vec3(0.75 * far, 0.15, -0.65), vec3(0.65 * far, 0.0, 0.75)),
                share: 0.9,
            };
            hands[side] = hands[side].mix(there, it.drags.abs().min(1.0));
        }
        if it.grabs > 0.0 {
            // The back hand holds the edge between his feet.
            let there = Limb {
                at: vec3(-WIDE - 0.01, deck(-0.10) + 0.05, -0.10),
                pole: vec3(-0.9, 0.3, -0.4),
                turn: self.palm(1, vec3(0.35, -0.9, 0.0), vec3(0.9, 0.35, 0.0)),
                share: 1.0,
            };
            hands[1] = hands[1].mix(there, it.grabs.min(1.0));
        }
        Shape { hips, trunk, feet: self.stance(upper), hands }
    }
}

#[cfg(test)]
mod tests {
    use studio_town::surfboard::LONG;

    use super::*;
    use crate::body::tests::somebody;

    /// Every joint of him in the frame of the board.
    fn joints(body: &Body, it: &Aboard) -> Vec<Joint> {
        let pose = body.aboard(it).unwrap();
        body.standing(&pose)
    }

    #[test]
    fn he_lies_on_his_belly_sits_astride_and_stands_on_both_feet() {
        let Some(play) = somebody() else { return };
        let body = play.body.unwrap();
        let at = |it: &Aboard, name: &str| joints(&body, it)[body.bone(name).unwrap()].place;
        let lies = Aboard::default();
        let (head, hips, foot) = (at(&lies, "Head"), at(&lies, "Hips"), at(&lies, "LeftFoot"));
        println!("lies: head {head:.2}, hips {hips:.2}, foot {foot:.2}");
        assert!(head.z > hips.z + 0.4 && hips.z > foot.z + 0.7 && head.y > hips.y + 0.1, "head {head}, hips {hips}, foot {foot}");
        for stroke in 0..20 {
            let paddles = Aboard { stroke: stroke as f32 / 20.0, paddles: 1.0, ..lies };
            for name in ["LeftHand", "RightHand"] {
                let hand = at(&paddles, name);
                // Beside the board while it is below its deck, and never through it.
                assert!(hand.y > deck(hand.z) || hand.x.abs() > WIDE - 0.02, "{name} at {hand} in stroke {stroke}");
            }
        }
        let sits = Aboard { sits: 1.0, ..lies };
        let (head, hips) = (at(&sits, "Head"), at(&sits, "Hips"));
        let feet = ["LeftFoot", "RightFoot"].map(|it| at(&sits, it));
        println!("sits: head {head:.2}, hips {hips:.2}, feet {feet:.2?}");
        assert!(head.y > hips.y + 0.5 && feet[0].x > WIDE && feet[1].x < -WIDE && feet[0].y < -0.3);
        for (low, tilt) in [(0.0, Vec2::ZERO), (1.0, Vec2::ZERO), (-0.3, Vec2::ZERO), (0.4, Vec2::new(0.5, 0.0)), (0.4, Vec2::new(-0.5, 0.1))] {
            let rides = Aboard { stands: 1.0, low, tilt, ..lies };
            let (head, hips) = (at(&rides, "Head"), at(&rides, "Hips"));
            let feet = ["LeftFoot", "RightFoot"].map(|it| at(&rides, it));
            println!("rides {low} {tilt}: head {head:.2}, hips {hips:.2}, feet {feet:.2?}");
            assert!((feet[0].z - FEET[0]).abs() < 0.06 && (feet[1].z - FEET[1]).abs() < 0.06, "{feet:?}");
            assert!(feet.iter().all(|it| (0.02..0.14).contains(&(it.y - deck(it.z)))), "{feet:?}");
            assert!(head.y > hips.y + 0.25 && hips.y > 0.4, "head {head}, hips {hips}");
        }
    }

    #[test]
    fn he_gets_to_his_feet_without_a_jolt() {
        let Some(play) = somebody() else { return };
        let body = play.body.unwrap();
        let mut before: Option<Vec<Joint>> = None;
        let mut most = (0.0_f32, 0);
        for step in 0..=33 {
            let it = Aboard { stands: step as f32 / 33.0, ..Aboard::default() };
            let now = joints(&body, &it);
            if let Some(before) = &before {
                for (bone, (a, b)) in now.iter().zip(before).enumerate() {
                    let far = a.place.distance(b.place);
                    if far > most.0 {
                        most = (far, bone);
                    }
                }
            }
            // Neither foot goes through the board. Behind its tail there is none.
            for name in ["LeftFoot", "LeftToeBase", "RightFoot", "RightToeBase"] {
                let at = now[body.bone(name).unwrap()].place;
                let beside = at.x.abs() > WIDE || at.z.abs() > LONG;
                assert!(beside || at.y > deck(at.z) - 0.02, "{name} is at {at} in step {step}, and the deck at {}", deck(at.z));
            }
            before = Some(now);
        }
        // In one step of the physics: a foot that swings under him goes 9 m a second. An elbow that flips over to
        // the other side goes far more than that.
        println!("at most {:.3} m, by {}", most.0, body.name_of(most.1));
        assert!(most.0 < 0.24, "{} jumps by {} m", body.name_of(most.1), most.0);
    }
}
