//! What one hears of crashes: metal that crumples or rubs along something, glass
//! that bursts, parts that fall on the road, and small trees that are knocked over.

use glam::{Vec2, Vec3, vec2};

use super::survey::Sum;
use super::{CLEAR, Hearing, Noise};
use crate::car::Car;
use crate::damage::News;
use crate::felled::Rustle;
use crate::loose::Landed;
use crate::math::smoothing;

/// The names of its short sounds in the library, and of the one that goes on.
pub const SHORT: [&str; 4] = ["crunch", "shatter", "clank", "snap"];
pub const SCRAPE: &str = "scrape";
/// Seconds after a crunch until the next one is heard, unless that is far harder.
const APART: f32 = 0.16;
/// So many parts are heard at most that hit the ground in the same moment.
const AT_ONCE: usize = 3;

/// What crashes did since somebody last listened, and what is still to be heard
/// of those before.
#[derive(Default)]
pub struct Blows {
    /// Where the hardest one was, and how fast, in metres a second.
    crash: Option<(Vec3, f32)>,
    /// Where glass burst, and how many square metres of it.
    glass: Option<(Vec3, f32)>,
    /// Where metal rubs along something, and how strongly, from 0 to 1.
    rubs: Option<(Vec3, f32)>,
    landed: Vec<Landed>,
    /// Seconds since the last crunch, and how fast that crash was.
    since: f32,
    speed: f32,
    /// Where the scraping is that one hears, and how strong.
    scrape: (Vec3, f32),
}

/// How loud the thump of a crash is, what is lost of its high part, and its pitch, for
/// one that is as hard as one against a wall at so many metres a second.
fn thump(speed: f32) -> (f32, f32, f32) {
    let hard = ((speed - 3.5) / 15.0).clamp(0.0, 1.0);
    (4.0 + 14.0 * hard.sqrt(), 3000.0 * 5.0_f32.powf(hard), 0.86 - 0.34 * hard)
}

impl Hearing {
    /// What happened to a car in one step of the physics.
    pub fn crash(&mut self, car: &Car, news: &[News]) {
        let (place, turn) = car.now;
        let there = |at: Vec3| place + turn * at;
        let blows = &mut self.blows;
        for it in news {
            match *it {
                News::Crash { at, speed } => {
                    if blows.crash.is_none_or(|it| it.1 < speed) {
                        blows.crash = Some((there(at), speed));
                    }
                }
                News::Glass { part } | News::Lamp { part } => {
                    let it = car.damage.parts[part];
                    let size = it.high - it.low;
                    let area = (size.x * size.y).max(size.y * size.z).max(size.z * size.x);
                    let before = blows.glass.map_or(0.0, |it| it.1);
                    blows.glass = Some((there(it.middle()), before + area));
                }
                News::Scrape { at, hard, slides } => {
                    let strong = (hard.sqrt() * slides / 14.0).min(1.0);
                    if blows.rubs.is_none_or(|it| it.1 < strong) {
                        blows.rubs = Some((there(at), strong));
                    }
                }
                News::Off { .. } => {}
            }
        }
    }

    /// Parts that have just hit the ground.
    pub fn land(&mut self, landed: impl IntoIterator<Item = Landed>) {
        self.blows.landed.extend(landed);
    }

    /// Small trees that have just been hit, or have come down. There is no recording of
    /// wood that breaks, so one hears twigs and leaves: steps in dry leaves, higher for
    /// the twigs that snap and deeper for the crown that sweeps down, and a dull knock on
    /// the trunk. The larger the tree, the louder and the deeper.
    pub fn rustle(&mut self, trees: &[Rustle]) {
        for it in trees {
            let large = ((it.tall - 3.0) / 5.0).clamp(0.0, 1.0);
            let stout = (it.thick / 0.14).clamp(0.3, 1.0);
            if it.lands {
                self.call_near("step_leaves", it.at, 7.0 + 4.0 * large, CLEAR, 0.62 - 0.14 * large, 1.2);
                self.call_near("step_grass", it.at, 3.0 + 4.0 * large, CLEAR, 0.55, 1.2);
                self.call_near("step_hard", it.at, 1.0 + 5.0 * stout, 700.0, 0.6, 1.0);
            } else {
                self.call_near("step_leaves", it.at, 8.0 + 3.0 * large, CLEAR, 1.3, 0.8);
                self.call_near("step_leaves", it.at, 5.0 + 3.0 * large, CLEAR, 0.8, 1.0);
                self.call_near("door", it.at, -2.0 + 6.0 * stout, 1500.0, 1.5 - 0.4 * stout, 1.2);
            }
        }
    }

    /// The barrier of a toll gate that a car has just broken off: a short high crack, and the dull knock on the car.
    pub fn snaps(&mut self, at: Vec3) {
        self.call_near("snap", at, 10.0, CLEAR, 1.0, 1.5);
        self.call_near("step_hard", at, 5.0, 2200.0, 0.7, 1.0);
    }

    /// Lets all of that be heard, `seconds` after the last time.
    pub(super) fn crashes(&mut self, seconds: f32) {
        self.blows.since += seconds;
        if let Some((place, speed)) = self.blows.crash.take() {
            // One crash goes on for a few steps, and gets worse in each of them.
            if self.blows.since > APART || speed > 1.5 * self.blows.speed {
                (self.blows.since, self.blows.speed) = (0.0, speed);
                // Metal that gives way, and below it the slam of a car door, slowed down until it is as heavy as a
                // whole car. A soft one is only that slam.
                let (level, clear, pitch) = thump(speed);
                let bends = ((speed - 4.0) / 6.0).clamp(0.0, 1.0);
                if bends > 0.0 {
                    self.call_near("crunch", place, level + 1.0 - 9.0 * (1.0 - bends), 1.6 * clear, 0.45 + 0.75 * pitch, 1.8);
                }
                self.call_near("door", place, level, clear, pitch, 2.2);
                self.call_near("door", place, level - 4.0, 1.4 * clear, 1.5 * pitch, 2.2);
                self.call_near("step_hard", place, level, 2200.0, 0.8 * pitch, 1.0);
                // It is more than a bump.
                self.firm = 0.4;
            }
        }
        if let Some((place, area)) = self.blows.glass.take() {
            let level = (5.0 + 10.0 * (area / 0.5).max(0.05).log10()).min(12.0);
            let small = 1.0 - (area / 0.4).min(1.0);
            self.call_near("shatter", place, level, CLEAR, 1.0 + 0.3 * small, 2.0);
        }
        let mut landed = std::mem::take(&mut self.blows.landed);
        landed.sort_by(|a, b| (b.hard * b.mass).total_cmp(&(a.hard * a.mass)));
        for it in landed.into_iter().take(AT_ONCE) {
            let level = -3.0 + 2.2 * (it.hard - 1.0).clamp(0.0, 6.0) + 6.0 * (it.mass / 10.0).log10();
            // Small parts ring higher, and plastic hardly rings at all.
            let clear = if it.plastic { 3800.0 } else { 14_000.0 };
            self.call_near("door", it.at, level, clear, 1.15 * (14.0 / it.mass).powf(0.18), 1.2);
        }
        let (place, strong) = self.blows.rubs.take().unwrap_or((self.blows.scrape.0, 0.0));
        let heard = &mut self.blows.scrape;
        heard.0 = place;
        heard.1 += (strong - heard.1) * smoothing(seconds, if strong > heard.1 { 0.025 } else { 0.10 });
    }

    /// The scraping, for somebody at `eye` who looks along `ahead`.
    pub(super) fn scraping(&self, eye: Vec3, ahead: Vec2, key: u64) -> Option<Noise> {
        let (place, strong) = self.blows.scrape;
        if strong < 0.01 {
            return None;
        }
        let mut sum = Sum::default();
        let metres = place.distance(eye);
        sum.add(vec2(place.x - eye.x, place.z - eye.z), metres, 225.0 / (metres * metres + 225.0));
        let mut placing = sum.placing(7.0 + 20.0 * strong.log10(), ahead);
        placing.pitch = 0.85 + 0.3 * strong;
        Some(Noise { key, sound: SCRAPE, placing })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harder_crashes_are_louder_brighter_and_deeper() {
        let all: Vec<_> = [4.0, 5.6, 11.0, 16.7, 28.0].map(thump).into();
        for pair in all.windows(2) {
            assert!(pair[0].0 < pair[1].0 && pair[0].1 < pair[1].1 && pair[0].2 > pair[1].2, "{pair:?}");
        }
        assert!(all[0].0 > 4.0 && all[4].0 < 18.5, "{all:?}");
    }
}
