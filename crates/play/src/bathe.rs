//! The player in the water. Where it is shallow he wades, slower the deeper it gets. Where it
//! reaches his shoulders it carries him: he treads water, swims with a calm stroke, or with a fast
//! one while the player holds the key for running, and stands again where a beach, a ramp or steps
//! lift him out of it. Whoever falls in goes under and comes up again. Nobody drowns, and the
//! camera stays above the surface: see the end of `Play::aim`.

use std::f32::consts::PI;

use glam::{Vec2, Vec3, vec2};

use crate::person::FLOATS;
use crate::water::{Dip, Limb, Splasher};
use crate::{Play, STEP, water};

/// The player in the water, for whoever draws what the water does around him: rings where he
/// stands in it or breaks its surface, and splashes where he beats it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bather {
    /// Where he breaks the surface: east and south, and how high the water stands there.
    pub place: Vec3,
    /// How fast he goes, in metres a second: east, up and south.
    pub velocity: Vec3,
    /// How far up his body the water reaches, in metres from his soles: 0.3 at his shins, about
    /// 1.4 while it carries him, and more than his 1.75 while he is under.
    pub reach: f32,
    /// How deep the water is there, in metres from its surface to the ground.
    pub depth: f32,
    /// It carries him: he swims, or treads water.
    pub swims: bool,
    /// How hard his arms and legs beat it right now, from 0 while he stands or glides to 1.
    pub beats: f32,
}

/// His limbs as they were drawn in the frame before, and when that was. For what a hand or a foot
/// throws up that hits the water.
#[derive(Clone, Debug, Default)]
pub(crate) struct Wading {
    limbs: Vec<Limb>,
    time: f32,
    /// Drops that are still to be thrown, less than one.
    owed: f32,
    /// How white the water is around him since he has fallen into it, from 1 down to 0.
    froth: f32,
    /// Seconds until his next stroke may be heard, on the surface and below it.
    calm: [f32; 2],
}
/// So many seconds lie between two strokes that one hears, on the surface and below it, and from
/// this speed on, in metres a second, one hears an arm that pulls through the water.
const HEARD: [f32; 2] = [0.28, 1.1];
const PULLS: f32 = 1.3;

/// How much of the speed of a wave somebody goes along with who stands in it up to his neck.
const WASHES: f32 = 0.5;
/// The first of his keys among everything that is in the water, one for each limb.
const LIMBS: u32 = 0x2000_0000;
/// Which of [`Body::limbs`](crate::body::Body::limbs) are his shins, those with his thighs, his forearms
/// with their hands, his trunk and his feet.
const SHINS: [usize; 2] = [0, 1];
const LEGS: [usize; 4] = [0, 1, 2, 3];
const HANDS: [usize; 2] = [4, 5];
const TRUNK: usize = 8;
const FEET: [usize; 2] = [10, 11];

impl Wading {
    /// What flies up from a hand or a foot whose end has gone from one place to another in so many
    /// seconds, where the surface is at `level` and the water so `deep`. `hits` is whether it has just
    /// come down on that.
    fn beats(&mut self, (was, is): (Vec3, Vec3), hits: bool, (level, deep): (f32, f32), seconds: f32, splasher: &mut Splasher) {
        let speed = (is - was) / seconds;
        let across = speed.with_y(0.0).clamp_length_max(5.0);
        let force = speed.length().min(5.0);
        // In water that hardly covers the ground there is little to throw.
        let thick = (deep / 0.10).clamp(0.0, 1.0).sqrt();
        let rises = was.y <= level && is.y > level && speed.y > 0.3;
        self.owed += thick
            * if hits {
                1.0 - 2.2 * speed.y.clamp(-4.0, 0.0) + 0.6 * across.length()
            } else if rises {
                0.5 + 0.8 * speed.y.min(4.0)
            } else {
                // Close to the surface it pushes the water ahead of it.
                let close = 1.0 - ((is.y - level).abs() / 0.10).min(1.0);
                12.0 * close * (speed.y.abs() + 0.8 * across.length() - 0.6).clamp(0.0, 3.0) * seconds
            };
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            let way = Vec2::from_angle(splasher.between(0.0, 2.0 * PI));
            let way = Vec3::new(way.x, 0.0, way.y);
            let up = (force * splasher.between(0.20, 0.60)).max(0.5) * thick;
            let velocity = way * (force * splasher.between(0.08, 0.38)) + across * splasher.between(0.25, 0.60) + Vec3::Y * up;
            let size = splasher.between(0.035, 0.070) * (0.8 + 0.16 * force);
            splasher.toss(is.with_y(level + 0.01) + 0.05 * way, velocity, size, level);
        }
    }
}

impl Wading {
    /// What a leg throws up that is pushed through the surface at `level`, where it goes through it.
    fn pushes(&mut self, was: &Limb, is: &Limb, level: f32, seconds: f32, splasher: &mut Splasher) {
        let through = |it: &Limb| {
            let share = (level - it.from.y) / (it.to.y - it.from.y);
            (0.0..1.0).contains(&share).then(|| it.from.lerp(it.to, share))
        };
        let (Some(was), Some(is)) = (through(was), through(is)) else { return };
        let speed = ((is - was) / seconds).with_y(0.0).clamp_length_max(6.0);
        let fast = speed.length();
        self.owed += 13.0 * (fast - 0.8).max(0.0).powi(2) * seconds;
        let ahead = speed.normalize_or_zero();
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            let aside = Vec3::new(-ahead.z, 0.0, ahead.x) * splasher.between(-1.0, 1.0);
            let up = (fast * splasher.between(0.12, 0.95)).max(0.4);
            let velocity = speed * splasher.between(0.30, 0.85) + aside * (0.45 * fast) + Vec3::Y * up;
            let size = splasher.between(0.05, 0.13) * (0.7 + 0.16 * fast);
            splasher.toss(is + 0.07 * ahead + 0.05 * aside + 0.01 * Vec3::Y, velocity, size, level);
        }
    }
}

impl Play {
    /// What his limbs do to the water in this frame, in which they are there: waves around each
    /// of them, and drops where a hand or a foot hits it.
    pub(crate) fn wades(&mut self, limbs: &[Limb]) -> Vec<Dip> {
        let mut wading = std::mem::take(&mut self.wading);
        let land = &self.around.land;
        let lowest = limbs.iter().flat_map(|it| [it.from, it.to]).min_by(|a, b| a.y.total_cmp(&b.y));
        if lowest.is_none_or(|it| water::surface(land, it, self.time).is_none_or(|level| level < it.y - 0.1)) {
            return Vec::new();
        }
        let seconds = self.time - wading.time;
        if wading.limbs.len() == limbs.len() && (0.002..0.12).contains(&seconds) {
            for index in [FEET, HANDS].concat() {
                let (was, is) = (wading.limbs[index], limbs[index]);
                let Some(level) = water::surface(land, is.to, self.time) else { continue };
                // In a crawl his hand only skims the surface, but his elbow comes out of it.
                let dips = |was: Vec3, is: Vec3| was.y > level && is.y <= level;
                let hand = HANDS.contains(&index);
                let hits = dips(was.to, is.to) || hand && dips(was.from, is.from);
                let deep = level - land.ground(vec2(is.to.x, is.to.z));
                wading.beats((was.to, is.to), hits, (level, deep), seconds, &mut self.splasher);
                let paddles = self.person.swims || self.is_surfing();
                let Some(hearing) = self.hearing.as_mut().filter(|_| paddles) else { continue };
                // Its own speed, and not that of the swimmer.
                let speed = ((is.to - was.to) / seconds - self.person.velocity).length();
                if hits && wading.calm[0] <= 0.0 {
                    hearing.stroke(speed);
                    wading.calm[0] = HEARD[0];
                } else if hand && is.to.y < level && speed > PULLS && wading.calm[1] <= 0.0 {
                    hearing.pull();
                    wading.calm[1] = HEARD[1];
                }
            }
            wading.calm = wading.calm.map(|it| it - seconds);
            for index in LEGS.into_iter().filter(|_| !self.person.swims) {
                let (was, is) = (wading.limbs[index], limbs[index]);
                if let Some(level) = water::surface(land, is.to, self.time) {
                    wading.pushes(&was, &is, level, seconds, &mut self.splasher);
                }
            }
            let [was, is] = [&wading.limbs[TRUNK], &limbs[TRUNK]].map(|it| 0.5 * (it.from + it.to));
            let falls = (was.y - is.y) / seconds;
            if let Some(level) = water::surface(land, is, self.time).filter(|it| was.y > *it && is.y <= *it && falls > 1.6) {
                self.splasher.plunge(is.with_y(level + 0.02), falls, 0.26, self.time);
                if let Some(hearing) = &mut self.hearing {
                    hearing.plunge(falls);
                }
                wading.froth = 1.0;
            }
            wading.froth = (wading.froth - 2.5 * seconds).max(0.0);
        }
        (wading.limbs, wading.time) = (limbs.to_vec(), self.time);
        let froth = wading.froth;
        self.wading = wading;
        // A crawl beats the water white, a calm stroke hardly does.
        let hurries = self.body.as_ref().map_or(0.0, |it| it.beats() - 0.45).clamp(0.0, 0.25) * 4.0;
        // And so does whoever runs through it.
        let hurries = if self.person.swims { hurries } else { ((self.person.pace - 1.3) / 3.0).clamp(0.0, 0.6) };
        // On his feet he pushes against the water, and does not glide through it.
        let wider = if self.person.swims { 1.0 } else { 1.45 };
        let dips = limbs.iter().enumerate().filter_map(|(index, it)| {
            let limb = Limb { half: wider * it.half, ..*it };
            let dip = water::dip_of_limb(LIMBS + index as u32, land, &limb, self.time)?;
            Some(Dip { churns: froth.max(if SHINS.contains(&index) { hurries } else { 0.0 }), ..dip })
        });
        dips.collect()
    }

    /// The player in the water, if he is in it on his feet or swims: see [`Bather`].
    pub fn bather(&self) -> Option<Bather> {
        if self.driving.is_some() || self.is_aboard() {
            return None;
        }
        let feet = self.person.feet;
        let land = &self.around.land;
        let level = water::surface(land, feet, self.time)?;
        (level > feet.y).then(|| Bather {
            place: feet.with_y(level),
            velocity: self.person.velocity,
            reach: level - feet.y,
            depth: level - land.ground(vec2(feet.x, feet.z)),
            swims: self.person.swims,
            beats: self.body.as_ref().map_or(0.0, |it| it.beats()),
        })
    }

    /// How far the waves that break raise the water right now where he wades, in metres, and how fast that
    /// pushes him along the ground.
    pub(crate) fn washes(&self, time: f32) -> (f32, Vec2) {
        let (feet, land) = (self.person.feet, &self.around.land);
        let Some((spot, depth)) = water::breaks(land, feet).filter(|_| !self.person.dry) else { return (0.0, Vec2::ZERO) };
        let at = vec2(feet.x, feet.z);
        let wave = spot.height(at, depth, time);
        let reach = ((self.person.wet(land) + wave) / FLOATS).clamp(0.0, 1.0);
        (wave, spot.drift(at, depth, time) * WASHES * reach * reach)
    }

    /// One step of somebody whom the water carries, who wants to go the way of `wish`. Returns
    /// what [`Play::walk`] returns: no leg comes down on anything.
    pub(crate) fn swim(&mut self, wish: Vec2, time: f32) -> (f32, Vec3, bool) {
        let before = (PI, self.person.velocity, self.person.grounded);
        let feet = self.person.feet;
        let land = self.around.land.clone();
        let level = water::surface(&land, feet, time).unwrap_or(feet.y);
        let flow = water::carries(&land, feet, time);
        let out = self.person.gets_free(&self.around, STEP);
        let free = self.person.free_way(&self.around, wish);
        self.person.swim(&self.around, free + out, (level, flow), STEP);
        if let Some(body) = &mut self.body {
            // Below the swimmer he stands still, for when the ground comes back.
            body.wet = level - self.person.feet.y;
            body.step(&self.person, (Vec2::ZERO, Vec2::ZERO), false, 1.0);
            body.settle(&self.person, |_| None);
        }
        before
    }

    /// Where somebody swims who has got out of a car that went under, beside it.
    pub(crate) fn afloat_beside(&self, place: Vec3) -> Option<Vec3> {
        let level = self.around.land.water_around(place)?;
        Some(place.with_y(level - FLOATS))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::vec3;
    use studio_core::{HeightField, Network, Swell};
    use studio_town::Settled;

    use super::*;
    use crate::land::Land;
    use crate::person::STROKES;
    use crate::{Controls, Start, keys};

    /// Somebody of the library on a beach that goes down to the south by 20 cm a metre, into a
    /// sea whose surface is 30 cm below where he stands.
    fn on_the_beach() -> Option<Play> {
        let people = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")).ok()?;
        let slope = |row: usize| (256.0 - row as f32) * 2.0 * 0.2;
        let land = Land {
            heights: Arc::new(HeightField::new(1024.0, 513, (0..513 * 513).map(|index| slope(index / 513)).collect())),
            roads: Arc::new(Network::default()),
            settled: Arc::new(Settled::default()),
            sea: Some(-0.3),
            pools: Vec::new(),
            swell: Swell::default(),
        };
        let mut play = Play::new(land, Start::Standing { feet: vec3(0.0, 0.05, 0.0), facing: 0.0 });
        for _ in 0..5000 {
            play.update(STEP, &Controls::default());
            if !play.status().loading {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(!play.status().loading && play.embody(0, people.into_iter().next()?.rig));
        Some(play)
    }

    fn press(play: &mut Play, script: &str, mut each: impl FnMut(&mut Play)) {
        for controls in keys(script).unwrap() {
            // As the app does it, or no time goes by between what is drawn.
            play.time += STEP;
            play.update(STEP, &controls);
            each(play);
        }
    }

    #[test]
    fn he_wades_in_swims_and_comes_out_again() {
        let Some(mut play) = on_the_beach() else { return };
        press(&mut play, ". 0.5", |_| {});
        assert!(play.bather().is_none(), "he stands on the sand");
        // Down the beach and out to sea.
        let mut slowest = f32::MAX;
        press(&mut play, "S 16", |play| {
            let it = play.bather();
            if it.is_some_and(|it| !it.swims && it.reach > 0.9) {
                slowest = slowest.min(play.person.pace);
            }
        });
        let out = play.bather().expect("he is in the water");
        assert!(slowest < 0.75 * crate::WALK, "the water does not hold his legs: {slowest} m/s");
        assert!(out.swims && out.depth > 1.5, "he does not swim: {out:?}");
        assert!((out.reach - FLOATS).abs() < 0.08, "it carries him {} m deep", out.reach);
        assert!((play.person.pace - STROKES.0).abs() < 0.15, "a calm stroke of {} m/s", play.person.pace);
        press(&mut play, "Sr 3", |_| {});
        assert!((play.person.pace - STROKES.1).abs() < 0.2, "a fast stroke of {} m/s", play.person.pace);
        // He stays where he is, and does not sink.
        press(&mut play, ". 4", |play| assert!(play.bather().is_some_and(|it| it.reach < FLOATS + 0.1)));
        assert!(play.person.pace < 0.1 && play.bather().is_some_and(|it| it.swims));
        // And back onto the sand.
        press(&mut play, "W 32", |play| {
            let frame = play.shown();
            assert!(frame.people[0].bones.iter().flatten().all(|it| it.is_finite()));
        });
        assert!(play.bather().is_none() && play.person.grounded, "he is still in it: {:?}", play.bather());
    }

    /// Falling in throws up water that comes down again, and one hears it, and the strokes later.
    #[test]
    fn whoever_falls_in_splashes_and_is_heard() {
        let Some(mut play) = on_the_beach() else { return };
        play.person.put(vec3(0.0, 2.5, 30.0), PI);
        let mut thrown = 0;
        let mut hears = |play: &mut Play, script: &str| {
            let mut heard = Vec::new();
            press(play, script, |play| {
                let wet = play.shown().wet;
                thrown += wet.sprays.len() + wet.ribs.len();
                assert!(wet.sprays.iter().all(|it| it.velocity.is_finite() && it.velocity.length() < 12.0 && it.lasts <= 3.0));
                let noises = play.hear(STEP, studio_core::Sun { azimuth: 230.0, elevation: 48.0 }).noises;
                heard.extend(noises.iter().map(|it| it.sound).filter(|it| ["splash", "wash", "plop"].contains(it)));
            });
            heard
        };
        let falls = hears(&mut play, ". 2");
        assert_eq!(falls.iter().filter(|it| **it == "splash").count(), 1, "{falls:?}");
        let swims = hears(&mut play, "Sr 4");
        let strokes = swims.iter().filter(|it| **it == "plop").count();
        assert!((3..15).contains(&strokes), "{strokes} strokes in 4 s");
        assert!(thrown > 60, "only {thrown} handfuls");
    }

    /// The faster legs are pushed through the water, the more of it flies, and none from somebody
    /// who stands in it.
    #[test]
    fn legs_throw_the_water_that_they_push_through() {
        let Some(mut play) = on_the_beach() else { return };
        // Along the beach, where it reaches up to his knees.
        play.person.put(vec3(0.0, -0.7, 3.5), 0.5 * PI);
        let mut thrown = |script: &str| {
            let mut count = 0;
            press(&mut play, script, |play| count += play.shown().wet.sprays.len());
            count
        };
        thrown(". 1.5");
        let (stands, walks, runs) = (thrown(". 2"), thrown("D 2.5"), thrown("Dr 2.5"));
        assert!(stands <= 2, "{stands} handfuls around somebody who stands");
        assert!(runs > 25 && runs > 3 * walks, "{walks} handfuls walking, {runs} running");
        assert!(play.bather().is_some_and(|it| (0.15..0.7).contains(&it.reach)), "{:?}", play.bather());
    }

    #[test]
    fn whoever_falls_into_deep_water_comes_up_again() {
        let Some(mut play) = on_the_beach() else { return };
        play.person.put(vec3(0.0, 2.5, 30.0), PI);
        let (mut deepest, mut eye) = (0.0_f32, f32::MAX);
        press(&mut play, ". 5", |play| {
            deepest = deepest.max(-0.3 - play.person.feet.y);
            if play.bather().is_some() {
                eye = eye.min(play.view().eye.y);
            }
        });
        let it = play.bather().expect("he is in the water");
        assert!(deepest > FLOATS + 0.4, "he only went {deepest} m deep");
        assert!(it.swims && (it.reach - FLOATS).abs() < 0.08, "he has not come up: {it:?}");
        assert!(eye > -0.3 + 0.1, "the camera was under water, at {eye} m");
    }
}
