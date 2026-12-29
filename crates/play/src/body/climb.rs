//! How he gets up onto something with his hands: a knee-high step, a wall as high as his chest or one
//! that he can only just reach, a car, or a boat out of the water. Nobody was recorded doing that, so
//! it is worked out: his hips go along a way, his hands hold on to the edge, and his feet push off
//! the ground or the wall and step onto the top one after the other.
//!
//! All places are in the frame of the edge that his hands take hold of: z is ahead of him, y is up
//! and x is to his left.

use glam::{Mat4, Quat, Vec3, vec3};

use super::Body;
use super::act::Acted;
use super::ride::HIPS;
use crate::door::ease;

/// Up to so high he only steps up, and higher than that he has to pull himself up, in metres.
const STEPS: f32 = 0.66;
const HANGS: f32 = 1.55;
/// Behind an edge the floor is that much lower: he steps onto the edge and over it.
const OVER: f32 = -0.2;
/// So far below an edge his hips are at most while he hangs from it with his arms stretched, and so
/// far above it once he rests on them.
const HANGING: f32 = -0.86;
const RESTS: f32 = 0.15;
/// Seconds until his hands are there, on land and out of the water, and until he goes up then.
const REACHES: [f32; 2] = [0.22, 0.36];
const GATHERS: f32 = 0.09;
/// Seconds to pull himself up to his chest, and more for each metre that it is higher, to push himself
/// up on his arms from there or from the ground, and for one foot, the other one, and to stand.
const PULLS: (f32, f32) = (0.42, 0.16);
const PUSHES: (f32, f32) = (0.32, 0.30);
const STEPS_UP: [f32; 3] = [0.29, 0.30, 0.22];
/// More seconds for the second foot if it goes over a rim and down behind it, and to stand then.
const DOWN: [f32; 2] = [0.13, 0.06];
/// The share of a swing of his leg after which its foot is over the edge.
const ROOM: f32 = 0.62;
/// Seconds of a step up, and more for each metre.
const STRIDES: (f32, f32) = (0.56, 0.44);

/// What he climbs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ledge {
    /// Where his soles are as he begins, and where he stands in the end.
    pub from: Vec3,
    pub to: Vec3,
    /// How far to the left of the way there he faces as he begins, in radians.
    pub yaw: f32,
    /// He comes out of the water.
    pub wet: bool,
}

/// Values at some moments, one after the other.
type Way<T> = Vec<(f32, T)>;

/// When he does what, in seconds, and where his hips are then.
struct Plan {
    /// His hands are there, he goes up, his chest is at the edge, he rests on his arms, one foot is on
    /// top, the other one, and he stands.
    at: [f32; 7],
    hips: Way<Vec3>,
    /// How far his hips, his chest and his head lean ahead.
    leans: Way<Vec3>,
}

/// Where one of his ankles goes, how far its toes point down meanwhile, in radians, and where its knee
/// points.
struct Tread {
    way: Way<Vec3>,
    toes: Way<Vec3>,
    knee: Way<Vec3>,
}

/// Where the knee of the left leg points: ahead, out beside a wall, up beside his chest, and as the foot
/// below it comes down.
const AHEAD: Vec3 = vec3(0.16, 0.2, 1.0);
const OUT: Vec3 = vec3(1.0, 0.1, 0.25);
const HIGH: Vec3 = vec3(0.6, 0.6, 0.55);
const LANDS: Vec3 = vec3(0.34, 0.6, 0.85);

impl Tread {
    fn then(&mut self, time: f32, place: Vec3, tips: f32, knee: Vec3) {
        self.way.push((time, place));
        self.toes.push((time, Vec3::X * tips));
        self.knee.push((time, knee));
    }

    fn last(&self) -> Vec3 {
        self.way.last().map_or(Vec3::ZERO, |it| it.1)
    }
}

/// Between these moments, without a jolt and without going past any of them.
fn glide(way: &[(f32, Vec3)], at: f32) -> Vec3 {
    let last = way.len() - 1;
    if at <= way[0].0 {
        return way[0].1;
    } else if at >= way[last].0 {
        return way[last].1;
    }
    let next = way.iter().position(|it| it.0 > at).unwrap_or(last).max(1);
    let slope = |index: usize| (way[index + 1].1 - way[index].1) / (way[index + 1].0 - way[index].0).max(1e-4);
    // It goes on through a moment as fast as before and after it, and rests where it turns around.
    let speed = |index: usize| {
        if index == 0 || index == last {
            return Vec3::ZERO;
        }
        let (a, b) = (slope(index - 1), slope(index));
        let mean = |a: f32, b: f32| if a * b > 0.0 { 2.0 * a * b / (a + b) } else { 0.0 };
        vec3(mean(a.x, b.x), mean(a.y, b.y), mean(a.z, b.z))
    };
    let ((from, a), (to, b)) = (way[next - 1], way[next]);
    let long = (to - from).max(1e-4);
    let t = (at - from) / long;
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0) + b * (3.0 * t2 - 2.0 * t3) + long * (speed(next - 1) * (t3 - 2.0 * t2 + t) + speed(next) * (t3 - t2))
}

impl Ledge {
    fn rise(&self) -> f32 {
        -self.from.y
    }

    /// He only puts one foot up there and follows it.
    fn is_a_step(&self) -> bool {
        self.rise() < STEPS && !self.wet
    }

    /// He pulls himself up before he can push himself up.
    fn hangs(&self) -> bool {
        self.rise() > HANGS || self.wet
    }

    /// The edge is a rim, and the floor behind it is lower.
    fn is_a_rim(&self) -> bool {
        self.to.y < OVER
    }

    fn plan(&self) -> Plan {
        let (rise, far, end) = (self.rise(), -self.from.z, self.to);
        let stands = |it: Vec3| it + Vec3::Y * HIPS;
        if self.is_a_step() {
            let all = STRIDES.0 + STRIDES.1 * rise + 0.12 * (far - 0.5).max(0.0) + 0.9 * (end.z - 0.45).max(0.0);
            let at = [0.16, 0.22, 0.30, 0.46, 0.50, 0.86, 1.0].map(|it| it * all);
            // He stands on his left leg until the other foot is up there, and leans over it then.
            let waits = HIPS - rise + 0.01;
            return Plan {
                at,
                hips: vec![
                    (0.0, stands(self.from)),
                    (0.24 * all, vec3(0.02, waits, self.from.z.max(-0.42))),
                    (0.46 * all, vec3(0.0, waits.max(end.y + 0.24), -0.27)),
                    (0.64 * all, vec3(-0.03, end.y + 0.62, end.z - 0.17)),
                    (0.86 * all, vec3(0.0, end.y + HIPS - 0.05, end.z - 0.02)),
                    (all, stands(end)),
                ],
                leans: vec![
                    (0.0, Vec3::ZERO),
                    (0.24 * all, vec3(-0.06, 0.12, 0.12)),
                    (0.50 * all, vec3(0.22, 0.52, 0.20)),
                    (0.86 * all, vec3(0.04, 0.10, 0.04)),
                    (all, Vec3::ZERO),
                ],
            };
        }
        let high = if self.wet { 0.36 * (rise - 2.2).clamp(0.0, 0.6) } else { 0.24 * ((rise - 1.3) / 1.1).clamp(0.0, 1.0) };
        let there = REACHES[usize::from(self.wet)] + high + 0.42 * (far - 0.45).max(0.0);
        let up = there + GATHERS;
        let (chest, rests) = if self.hangs() {
            let chest = up + PULLS.0 + PULLS.1 * (rise - HANGS).max(0.0);
            (chest, chest + PUSHES.0)
        } else {
            (up, up + PUSHES.1 * ((rise - 0.35) / 0.55).clamp(0.4, 1.0))
        };
        let first = rests + STEPS_UP[0];
        let down = if self.is_a_rim() { DOWN } else { [0.0; 2] };
        let second = first + STEPS_UP[1] + down[0] + 0.5 * (end.z - 0.45).max(0.0);
        let at = [there, up, chest, rests, first, second, second + STEPS_UP[2] + down[1]];
        // Down a little to jump, and up as far as his arms reach.
        let ground = HIPS - rise;
        let close = (-0.32_f32).max(self.from.z);
        let mut hips = vec![(0.0, stands(self.from))];
        let mut leans = vec![(0.0, Vec3::ZERO)];
        if self.hangs() {
            let hangs = ground.max(HANGING);
            let dips = if self.wet { 0.10 } else { 0.05 + 0.13 * ((hangs - ground) / 0.3).min(1.0) };
            hips.push((0.5 * there, vec3(0.0, ground - dips, 0.5 * (self.from.z + close))));
            hips.push((up, vec3(0.0, hangs, -0.28)));
            hips.push((chest, vec3(0.0, -0.34, -0.29)));
            leans.push((0.5 * there, vec3(0.08, 0.14, -0.20)));
            leans.push((up, vec3(-0.04, -0.06, -0.34)));
            leans.push((chest, vec3(0.04, 0.26, -0.06)));
        } else {
            hips.push((there, vec3(0.0, ground - 0.10, close)));
            leans.push((there, vec3(0.12, 0.34, 0.02)));
        }
        // His weight goes over the hand on the other side of the leg that swings up. His chest goes low
        // over the edge, and his hips come up behind it to make room for that leg.
        hips.push((rests, vec3(0.03, RESTS, -0.28)));
        leans.push((rests, vec3(0.20, 0.75, 0.10)));
        hips.push((rests + ROOM * (first - rests), vec3(0.04, 0.38, -0.30)));
        leans.push((rests + ROOM * (first - rests), vec3(0.46, 1.42, 0.40)));
        let rim = self.is_a_rim();
        hips.push((first, vec3(0.02, if rim { 0.44 } else { end.y + 0.45 }, -0.13)));
        leans.push((first, vec3(0.40, 1.10, 0.36)));
        hips.push((second, vec3(0.0, if rim { (end.y + HIPS - 0.10).max(0.36) } else { end.y + HIPS - 0.14 }, end.z - if rim { 0.16 } else { 0.05 })));
        leans.push((second, vec3(0.12, 0.30, 0.10)));
        hips.push((at[6], stands(end)));
        leans.push((at[6], Vec3::ZERO));
        Plan { at, hips, leans }
    }

    /// How long all of it takes, and after how many seconds he can go on on his own.
    pub fn seconds(&self) -> (f32, f32) {
        let at = self.plan().at;
        (at[6], at[5] + 0.5 * (at[6] - at[5]))
    }

    /// From when until when he hangs from his hands or rests on them, in seconds.
    #[cfg(test)]
    pub fn holds(&self) -> (f32, f32) {
        let at = self.plan().at;
        (at[1] + 0.08, at[3])
    }

    /// When his feet come down on top, in seconds.
    pub fn lands(&self) -> [f32; 2] {
        let at = self.plan().at;
        [at[4], at[5]]
    }

    /// Where he is after so many seconds: where his soles would be if he stood upright with his hips
    /// there. Once he goes on on his own, that is where he stands.
    pub fn soles(&self, time: f32) -> Vec3 {
        let plan = self.plan();
        let there = ease(plan.at[4], self.seconds().1 - 0.02, time);
        (glide(&plan.hips, time) - Vec3::Y * HIPS).lerp(self.to, there)
    }
}

impl Body {
    /// He climbs up there, whose edge is at `now`, and has done so for so many seconds. Before that he
    /// was at `standing`.
    pub(crate) fn climbs(&self, ledge: &Ledge, time: f32, now: Mat4, standing: Mat4) -> Option<Acted> {
        let pose = self.climbing(ledge, time)?;
        let blends = if ledge.wet { 0.32 } else if ledge.is_a_step() { 0.16 } else { 0.14 };
        Some(self.acts(pose, now, standing, ease(0.0, blends, time)))
    }

    /// The end of it, which fades away: there is `left` so much of it, while he stands or walks on in
    /// his own frame `own`.
    pub(crate) fn climbs_out(&self, ledge: &Ledge, time: f32, now: Mat4, own: Mat4, left: f32) -> Option<Acted> {
        Some(self.acts(self.climbing(ledge, time)?, now, own, left))
    }

    fn climbing(&self, ledge: &Ledge, time: f32) -> Option<studio_assets::people::Posture> {
        let upper = self.upper.as_ref()?;
        let sole = upper.rest(self.feet[0].leg()[2]).place.y;
        let plan = ledge.plan();
        let [there, up, chest, rests, first, second, stands] = plan.at;
        let (rise, end, rim, hangs, step) = (ledge.rise(), ledge.to, ledge.is_a_rim(), ledge.hangs(), ledge.is_a_step());
        let hips = glide(&plan.hips, time);
        let leans = glide(&plan.leans, time);
        // He turns to it as he takes hold of it.
        let turn = Quat::from_rotation_y(ledge.yaw * (1.0 - ease(0.0, 0.9 * there, time)));
        let begins = Quat::from_rotation_y(ledge.yaw);

        // The right foot goes first, and the left one pushes. Each of these is its ankle, and how far
        // its toes point down.
        let side = |foot: usize, x: f32| if foot == 0 { x } else { -x };
        let plant = |foot: usize| ledge.from + begins * vec3(side(foot, 0.10), 0.0, 0.0) + Vec3::Y * sole;
        let close = (-0.30_f32).max(ledge.from.z);
        let base = |foot: usize| vec3(side(foot, 0.11), sole - rise, close - if foot == 0 { 0.06 } else { 0.0 });
        let top = |foot: usize| vec3(side(foot, 0.11), end.y + sole, end.z + if foot == 0 { 0.03 } else { -0.04 });
        // What is far away he takes a step towards first.
        let walks = ledge.from.z < -0.42 && !ledge.wet;
        let feet = [0, 1].map(|foot| {
            let mut goes = Tread { way: vec![(0.0, plant(foot))], toes: vec![(0.0, Vec3::ZERO)], knee: vec![(0.0, AHEAD)] };
            if step {
                let over = end.y.max(0.0) + sole;
                if foot == 1 {
                    // The knee comes up first, with the shin hanging from it, and the foot goes over the edge.
                    let hung = vec3(-0.15, (0.5 * (sole - rise + over) + 0.04).min(over - 0.12), plant(foot).z.max(-0.46) - 0.03);
                    goes.then(0.05 * stands, plant(foot), 0.05, AHEAD);
                    goes.then(0.20 * stands, hung, 0.45, AHEAD);
                    goes.then(0.35 * stands, vec3(-0.15, over + 0.09, -0.13), 0.10, HIGH);
                    goes.then(0.48 * stands, top(foot), 0.0, LANDS);
                    goes.then(0.64 * stands, top(foot), 0.0, AHEAD);
                } else {
                    if walks {
                        goes.then(0.03 * stands, plant(foot), 0.0, AHEAD);
                        goes.then(0.17 * stands, base(foot).lerp(plant(foot), 0.4) + Vec3::Y * 0.05, 0.1, AHEAD);
                        goes.then(0.30 * stands, base(foot).lerp(plant(foot), 0.15), 0.0, AHEAD);
                    }
                    let last = goes.last();
                    goes.then(0.24 * stands, last + Vec3::Y * 0.03, 0.22, AHEAD);
                    goes.then(0.44 * stands, last + Vec3::Y * 0.02, 0.18, AHEAD);
                    goes.then(0.55 * stands, last + vec3(0.0, 0.10, 0.03), 0.75, AHEAD);
                    goes.then(0.74 * stands, vec3(0.15, over + 0.08, -0.08), 0.60, AHEAD);
                    goes.then(0.90 * stands, top(foot), 0.0, AHEAD);
                }
                return goes;
            }
            if walks {
                let (lifts, lands) = if foot == 1 { (0.0, 0.62) } else { (0.40, 1.0) };
                goes.then((lifts + 0.02) * there, plant(foot), 0.0, AHEAD);
                goes.then(0.5 * (lifts + lands) * there, plant(foot).lerp(base(foot), 0.55) + Vec3::Y * 0.06, 0.1, AHEAD);
                goes.then(lands * there, base(foot), 0.0, AHEAD);
            }
            let ground = goes.last();
            // How his legs hang below him once he rests on his arms: one straight down, and one that is on
            // its way out to the side already.
            let hung = [vec3(0.12, RESTS - 0.80, -0.30), vec3(-0.25, RESTS - 0.58, -0.38)][foot];
            if hangs {
                // Off the ground, then against the wall below the edge, and up along it.
                let hips = glide(&plan.hips, up).y;
                let low = (hips - 0.83).max(sole - rise);
                let leaves = hips > HIPS - rise + 0.02 || ledge.wet;
                goes.then(0.7 * there, ground, if leaves { 0.35 } else { 0.1 }, AHEAD);
                goes.then(up, vec3(side(foot, 0.10), low, -0.28), if leaves { 0.65 } else { 0.2 }, AHEAD);
                let pull = chest - up;
                if foot == 1 {
                    goes.then(up + 0.45 * pull, vec3(-0.14, -1.02, -0.22), -0.10, OUT);
                    goes.then(up + 0.90 * pull, vec3(-0.15, -1.00, -0.22), 0.05, OUT);
                } else {
                    goes.then(up + 0.50 * pull, vec3(0.12, low.max(-1.40), -0.26), 0.55, AHEAD);
                    goes.then(chest, vec3(0.13, -0.98, -0.24), 0.15, OUT);
                }
            } else {
                goes.then(up, ground, 0.12, AHEAD);
                goes.then(up + 0.30 * (rests - up), ground + vec3(0.0, 0.05, 0.0), 0.55, AHEAD);
            }
            goes.then(rests, hung, 0.50, OUT);
            // Up beside his hands, or onto the rim, further in if it is wide, and over it.
            let rest = vec3(-0.17, sole, (end.z - 0.32).clamp(0.03, 0.30));
            let swings = first - rests;
            if foot == 1 {
                goes.then(rests + 0.32 * swings, vec3(-0.27, -0.07, -0.31), 0.35, OUT.lerp(HIGH, 0.5));
                goes.then(rests + ROOM * swings, vec3(-0.24, sole + 0.08, -0.09), 0.15, HIGH);
                if rim {
                    goes.then(first, rest, 0.0, LANDS);
                    goes.then(second - 0.02, rest, 0.25, AHEAD);
                    goes.then(0.5 * (second + stands), vec3(-0.15, sole + 0.05, 0.4 * rest.z + 0.6 * end.z), 0.35, AHEAD);
                    goes.then(stands, top(foot), 0.0, AHEAD);
                } else {
                    goes.then(first, top(foot), 0.0, LANDS);
                    goes.then(second, top(foot), 0.0, AHEAD);
                }
            } else {
                let steps = second - first;
                goes.then(rests + ROOM * swings, vec3(0.13, -0.42, -0.36), 0.6, OUT);
                goes.then(first, vec3(0.14, -0.34, -0.31), 0.6, OUT);
                let (lifts, clears) = if rim { (0.28, 0.52) } else { (0.38, 0.68) };
                goes.then(first + lifts * steps, vec3(0.19, -0.02, -0.26), 0.7, OUT.lerp(AHEAD, 0.5));
                goes.then(first + clears * steps, vec3(0.17, sole + if rim { 0.12 } else { 0.08 }, -0.06), 0.45, AHEAD);
                goes.then(second, top(foot), 0.0, AHEAD);
            }
            goes
        });

        // Which of his hands holds on to it, how far it does so, and where.
        let lets_go = [first, first - 0.05];
        let holds = [0, 1].map(|hand| {
            if step {
                // Only what is above his knees he touches, with one hand.
                let light = if hand == 0 && rise > 0.55 { 0.9 } else { 0.0 };
                return light * ease(0.05 * stands, 0.28 * stands, time) * (1.0 - ease(0.52 * stands, 0.76 * stands, time));
            }
            let late = if hand == 0 { 0.03 } else { 0.0 };
            ease(0.02 + late, there + late, time) * (1.0 - ease(lets_go[hand], lets_go[hand] + 0.24, time))
        });
        // They carry him from when they have hold of it until the foot that swings up does.
        let carry = if step { 0.0 } else { ease(up - 0.03, up + 0.07, time) * (1.0 - ease(rests + 0.1 * (first - rests), first - 0.04, time)) };
        let over = if hangs { ease(chest - 0.10, rests - 0.04, time) } else { 1.0 };
        let wrists = [0, 1].map(|hand| vec3(side(hand, 0.21), -0.05, -0.05).lerp(vec3(side(hand, 0.23), 0.045, 0.05), over));
        let palms = [0, 1].map(|hand| {
            let hooked = self.palm(hand, vec3(0.0, 0.8, 0.6), vec3(0.0, -0.45, 0.9));
            hooked.slerp(self.palm(hand, vec3(side(hand, -0.35), -0.05, 1.0), Vec3::NEG_Y), over)
        });

        let tilted = |lean: f32| turn * Quat::from_rotation_x(lean);
        let trunk = [tilted(leans.x), tilted(leans.y), tilted(leans.z)];
        let mut pose = self.bowed(upper, hips, trunk);
        let mut placed = self.standing(&pose);
        // His hips give way a little so that both hands stay on it.
        let goes = self.follows(upper, &placed, [0, 1].map(|hand| (wrists[hand], holds[hand] * carry)));
        if goes.length() > 1e-3 {
            pose = self.bowed(upper, hips + goes.clamp_length_max(0.22), trunk);
            placed = self.standing(&pose);
        }
        for part in 0..2 {
            let left = [1.0, -1.0][part];
            let goes = &feet[part];
            let (ankle, tips, points) = (glide(&goes.way, time), glide(&goes.toes, time).x, glide(&goes.knee, time));
            let knee = turn * points.with_x(points.x * left);
            // A foot turns out together with its knee.
            let out = (0.8 * points.x.atan2(points.z)).min(0.75);
            let shoe = turn * Quat::from_rotation_y(out * left) * Quat::from_rotation_x(tips);
            upper.reach(&mut pose, &placed, self.feet[part].leg(), ankle, knee, Some(shoe));
            let arm = upper.arms[part];
            let (loose, hung) = upper.hangs(part, placed[arm[0]].place, turn);
            // His arms swing a little against his legs.
            let swings = vec3(0.04 * left, 0.05, 0.16 * (placed[self.feet[1 - part].leg()[0]].place.z - hips.z) + 0.10 * leans.y);
            let hand = (loose + turn * swings).lerp(wrists[part], holds[part]);
            let elbow = vec3(0.55 * left, -0.8, -0.5).lerp(vec3(0.5 * left, 0.15, -1.0), over * holds[part]);
            let placed = upper.shrugs(&mut pose, &placed, part, hand);
            upper.lay(&mut pose, &placed, arm, hand, turn * elbow, (hung.slerp(palms[part], holds[part]), 1.0));
        }
        Some(pose)
    }
}
