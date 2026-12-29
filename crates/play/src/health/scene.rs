//! How it ends, as in a film. The world slows down, and a camera of its own looks at him: from low beside him as he
//! falls and then from above, where it slowly rises, or from in front of him as he puts his hands behind his back.
//! Meanwhile the colours go, and with the second look the word comes that says what has become of him.

use glam::{Vec2, Vec3, Vec3Swizzles, vec3};
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::prelude::*;

use super::End;
use crate::door::ease;
use crate::follow::View;
use crate::land::FURNITURE;
use crate::math::{heading_of, smoothing, to_physics, way_of};
use crate::{Play, STEP};

/// One look at him: for how many seconds, and how all of this is as it begins and as it ends. How far away the camera
/// is on the plan, how high above the ground, how far above the middle of him it looks, and how wide it sees. It goes
/// so far around him meanwhile, in radians, and what is far behind him is so unsharp.
struct Look {
    lasts: f32,
    away: [f32; 2],
    high: [f32; 2],
    above: [f32; 2],
    fov: [f32; 2],
    turns: f32,
    blur: f32,
}

/// He falls and then lies there, he sits in a car, or the police have him.
const FALLS: [Look; 2] = [
    Look { lasts: 2.6, away: [3.5, 2.6], high: [0.28, 0.36], above: [0.12, 0.02], fov: [0.60, 0.50], turns: 0.32, blur: 0.010 },
    Look { lasts: 5.5, away: [0.75, 1.5], high: [2.7, 5.2], above: [0.0, 0.0], fov: [0.78, 0.78], turns: 0.55, blur: 0.0 },
];
const SITS: [Look; 2] = [
    Look { lasts: 2.6, away: [6.4, 5.2], high: [0.55, 0.70], above: [0.10, 0.05], fov: [0.60, 0.52], turns: 0.28, blur: 0.008 },
    Look { lasts: 5.5, away: [2.4, 3.6], high: [5.6, 9.0], above: [0.0, 0.0], fov: [0.78, 0.78], turns: 0.45, blur: 0.0 },
];
const YIELDS: [Look; 2] = [
    Look { lasts: 2.7, away: [2.7, 2.1], high: [0.62, 0.78], above: [0.34, 0.42], fov: [0.66, 0.58], turns: 0.22, blur: 0.009 },
    Look { lasts: 5.5, away: [4.4, 5.8], high: [1.9, 3.1], above: [0.05, 0.0], fov: [0.70, 0.70], turns: 0.40, blur: 0.004 },
];
/// Where it may stand around him, from where the camera was before, or for whoever is arrested from in front of him:
/// never so close to where it was that the picture only jumps, and rather on the same side of him.
const AROUND: [f32; 10] = [0.95, -0.95, 1.30, -1.30, 0.62, -0.62, 1.75, -1.75, 2.4, -2.4];
const FACING: [f32; 9] = [0.42, -0.42, 0.75, -0.75, 0.12, 1.10, -1.10, 1.50, -1.50];
/// With less than this share of the room that it wants, it leaves out a look.
const ROOM: f32 = 0.55;
/// It keeps that far from everything, and that far above the ground and above the water, in metres.
const MARGIN: f32 = 0.20;
const LOWEST: f32 = 0.22;
const DRY: f32 = 0.35;
/// If he falls from somewhere it does not wait for him further below than that.
const DEEPEST: f32 = 6.0;
/// It follows him so many seconds late.
const LATE: f32 = 0.16;
/// The first look begins only so many seconds after it has happened: until then one still sees it as before.
const WAITS: f32 = 0.16;
/// How fast the world goes on at the very moment and after it for whoever dies, and for whoever is arrested.
const SLOWS: ([f32; 2], f32) = ([0.18, 0.46], 0.55);
/// How much of the colours goes, by what becomes of him, and in how many seconds.
const DRAINS: ([f32; 2], f32) = ([0.90, 0.62], 2.2);

/// What that camera does right now.
#[derive(Default)]
pub(super) struct Scene {
    /// How many looks have had their turn, which one it is, for how many seconds, and from which way it looks at him in
    /// the middle of it. None if there has been no room for one.
    tried: usize,
    look: usize,
    since: f32,
    from: Option<f32>,
    /// The middle of him and how high the ground is below him, both followed a little late.
    him: Option<(Vec3, f32)>,
    pub view: Option<View>,
    /// So many metres away he is, and so unsharp is what is far behind him.
    pub sharp: Option<(f32, f32)>,
}

/// How fast the world goes on so many seconds after it has happened.
pub(super) fn pace(how: End, since: f32) -> f32 {
    match how {
        End::Dies => {
            let [first, then] = SLOWS.0;
            1.0 + (first - 1.0) * ease(0.0, 0.10, since) + (then - first) * ease(0.35, 1.3, since)
        }
        End::IsArrested => 1.0 + (SLOWS.1 - 1.0) * ease(0.0, 0.4, since),
    }
}

/// How much of the colours is gone by then, from 0 to 1.
pub(super) fn drains(how: End, since: f32) -> f32 {
    DRAINS.0[how as usize] * ease(0.0, DRAINS.1, since)
}

/// After so many seconds the word comes: together with the second look.
pub(super) fn word(how: End) -> f32 {
    WAITS + if how == End::Dies { FALLS[0].lasts } else { YIELDS[0].lasts }
}

fn between([from, to]: [f32; 2], share: f32) -> f32 {
    from + (to - from) * share
}

impl Look {
    /// Where the camera is and where it looks so much of the way through, if it looks at him from that way.
    fn at(&self, him: Vec3, ground: f32, from: f32, share: f32) -> (Vec3, Vec3) {
        let way = way_of(from + self.turns * (share - 0.5));
        let eye = (him + way * between(self.away, share)).with_y(ground + between(self.high, share));
        (eye, him + Vec3::Y * between(self.above, share))
    }
}

impl Play {
    /// The middle of him, and how high the ground below him is.
    fn lies_at(&self) -> (Vec3, f32) {
        let share = self.behind / STEP;
        let middle = match self.driving.and_then(|it| self.cars.get(it)) {
            Some(car) => car.shown(share).0 + 0.75 * Vec3::Y,
            None => self.falls_at(share).unwrap_or_else(|| self.person.shown(share).0 + 0.95 * Vec3::Y),
        };
        let ground = self.surface_below(middle + 0.3 * Vec3::Y).map_or(middle.y - 0.9, |it| it.y);
        (middle, ground.max(middle.y - DEEPEST))
    }

    fn looks_of(&self, how: End) -> &'static [Look; 2] {
        match how {
            End::IsArrested => &YIELDS,
            End::Dies if self.driving.is_some() => &SITS,
            End::Dies => &FALLS,
        }
    }

    /// How much of the way from there to there is free for a camera, from 0 to 1. Neither walls nor cars are in it,
    /// except for the one in which he sits, nor somebody of the police.
    fn sees_free(&self, him: Vec3, eye: Vec3) -> f32 {
        let (way, far) = ((eye - him).normalize_or(Vec3::Y), eye.distance(him));
        let big = InteractionGroups::new(Group::ALL, !(FURNITURE | Group::GROUP_2 | Group::GROUP_4), InteractionTestMode::And);
        let mut filter = QueryFilter::default().exclude_sensors().groups(big);
        if let Some(car) = self.driving.and_then(|it| self.cars.get(it)) {
            filter = filter.exclude_rigid_body(car.body);
        }
        let options = ShapeCastOptions { max_time_of_impact: far, stop_at_penetration: false, ..ShapeCastOptions::default() };
        let start = Pose::from_translation(to_physics(him));
        let hit = self.around.world.query_pipeline_with_filter(filter).cast_shape(&start, to_physics(way), &Ball::new(MARGIN), options);
        let goes = hit.map_or(far, |(_, hit)| (hit.time_of_impact - 0.05).clamp(0.0, far));
        // Whoever stands between them hides him, unless that is right beside him.
        let hides = |at: Vec3| {
            let to = at.xz() - him.xz();
            let along = to.dot(way.xz()) / way.xz().length_squared().max(1e-4);
            let passes = him.y + way.y * along;
            along > 1.3 && along < far + 0.6 && (to - way.xz() * along).length() < 0.55 && passes < at.y + 2.0
        };
        if self.police.officers().any(hides) { 0.5 * goes / far } else { goes / far }
    }

    /// From which way it has the most room to look at him like that.
    fn stands_at(&self, look: &Look, ways: impl Iterator<Item = f32>, him: Vec3, ground: f32) -> Option<f32> {
        let mut best = (ROOM, None);
        for from in ways {
            let free = [0.0, 0.5, 1.0].map(|share| self.sees_free(him, look.at(him, ground, from, share).0));
            let least = free.into_iter().fold(1.0, f32::min);
            if least > 0.97 {
                return Some(from);
            }
            if least > best.0 {
                best = (least, Some(from));
            }
        }
        best.1
    }

    /// The next picture of it, `since` seconds after it has happened and `seconds` after the last one, both in the time
    /// of whoever watches.
    pub(super) fn films_the_end(&mut self, scene: &mut Scene, how: End, since: f32, seconds: f32) {
        if since < WAITS {
            return;
        }
        let (middle, below) = self.lies_at();
        let late = smoothing(seconds, LATE);
        let (him, ground) = scene.him.map_or((middle, below), |it| (it.0.lerp(middle, late), it.1 + (below - it.1) * late));
        let looks = self.looks_of(how);
        scene.since += seconds;
        if scene.tried == 0 || scene.tried == 1 && scene.since > looks[0].lasts {
            let look = scene.tried;
            scene.tried += 1;
            let ways: Vec<f32> = if how == End::IsArrested {
                let ahead = self.captor().map_or(self.person.facing, |it| heading_of(self.person.feet - it));
                FACING.iter().map(|it| ahead + if look == 0 { *it } else { it.signum() * (it.abs() + 0.9) }).collect()
            } else {
                let before = heading_of(scene.view.unwrap_or_else(|| self.view()).eye - him);
                AROUND.iter().map(|it| before + it).collect()
            };
            // Without room for the second one it stays with the first.
            if let Some(from) = self.stands_at(&looks[look], ways.into_iter(), him, ground) {
                (scene.look, scene.since, scene.from) = (look, 0.0, Some(from));
                self.cuts = true;
            }
        }
        scene.him = Some((him, ground));
        let Some(from) = scene.from else { return };
        let look = &looks[scene.look];
        // Slower and slower, but it never quite stops.
        let share = (1.0 - (-1.6 * scene.since / look.lasts).exp()) / (1.0 - (-1.6_f32).exp());
        let (eye, target) = look.at(him, ground, from, share);
        let eye = him + (eye - him) * self.sees_solid(him, eye);
        let mut high = eye.y;
        // On a slope, but not on the ground above a tunnel.
        let slope = self.around.land.ground(eye.xz());
        if slope < him.y + 1.2 {
            high = high.max(slope + LOWEST);
        }
        if let Some(level) = self.around.land.water_around(eye) {
            high = high.max(level + DRY);
        }
        // Somebody holds it in their hands.
        let wave = |quick: f32, late: f32| (quick * since + late).sin();
        let eye = eye.with_y(high) + 0.006 * vec3(wave(1.7, 0.4), wave(2.3, 1.2), wave(1.9, 2.6));
        let way = (target - eye).normalize_or(Vec3::NEG_Z);
        let sway = 0.0035 * Vec2::new(wave(1.1, 0.0) + 0.5 * wave(2.7, 1.0), wave(1.4, 2.0) + 0.5 * wave(3.1, 0.0));
        scene.view = Some(View { eye, heading: heading_of(way) + sway.x, pitch: way.y.clamp(-1.0, 1.0).asin().max(-1.50) + sway.y, fov: between(look.fov, share) });
        scene.sharp = (look.blur > 0.0).then(|| (target.distance(eye), look.blur));
    }

    /// Only walls are in its way once it has begun.
    fn sees_solid(&self, him: Vec3, eye: Vec3) -> f32 {
        let far = eye.distance(him).max(0.1);
        crate::follow::clear(&self.around, him, (eye - him) / far, far, None) / far
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Controls;
    use crate::ride::tests::block;

    /// Where he is, and how the camera looks at him, once for every step until he goes on elsewhere.
    fn films(play: &mut Play) -> Vec<(Vec3, View, bool)> {
        let mut all = Vec::new();
        for _ in 0..(20.0 / STEP) as usize {
            play.cuts = false;
            play.time += STEP;
            play.update(STEP, &Controls::default());
            if play.ending().is_none_or(|it| it.cost.is_some()) {
                break;
            }
            all.push((play.lies_at().0, play.view(), play.cuts));
        }
        all
    }

    #[test]
    fn the_world_gets_slow_and_the_colours_go() {
        for how in [End::Dies, End::IsArrested] {
            let paces: Vec<f32> = (0..60).map(|it| pace(how, 0.1 * it as f32)).collect();
            assert!(paces[0] == 1.0 && paces.iter().all(|it| (0.15..=1.0).contains(it)) && paces[59] < 0.6, "{paces:?}");
            assert!(drains(how, 0.0) == 0.0 && drains(how, 3.0) > 0.5 && drains(how, 3.0) < 1.0);
            assert!(word(how) > 2.0 && word(how) < super::super::BEFORE[how as usize] - 1.5, "one cannot read it");
        }
    }

    #[test]
    fn a_camera_of_its_own_looks_at_him_as_he_dies() {
        let Some(mut play) = block() else { return };
        for _ in 0..240 {
            play.time += STEP;
            play.update(STEP, &Controls::default());
        }
        let before = play.view().eye;
        play.hurts(1.0);
        let seen = films(&mut play);
        assert!(seen.iter().filter(|it| it.2).count() == 2, "{} cuts", seen.iter().filter(|it| it.2).count());
        let begins = seen.iter().position(|it| it.2).unwrap();
        for (him, view, _) in &seen[begins..] {
            let way = him - view.eye;
            let looks = crate::follow::look_way(view.heading, view.pitch);
            assert!(way.length() < 9.0 && way.length() > 0.8, "it is {:.1} m away", way.length());
            assert!(looks.angle_between(way) < 0.30, "he is {:.0} degrees off", looks.angle_between(way).to_degrees());
            assert!(play.sees_solid(*him, view.eye) > 0.9, "there is a wall between them");
        }
        // First low beside him, then from above, and never from where it was.
        let (first, last) = (seen[begins + 3].1, seen[seen.len() - 2].1);
        assert!(first.eye.distance(before) > 1.0 && first.pitch.abs() < 0.5 && last.pitch < -0.7, "{first:?} {last:?}");
        assert!(play.tempo() == 1.0 && play.drained() == 0.0 && play.seen_ending().is_none());
    }
}
