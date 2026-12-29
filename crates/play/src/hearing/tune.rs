//! The music of a night club: how loud and how clear it is in each of its rooms, in the
//! street in front of it and further away. scripts/club/remix.py has made it, and it is
//! always the same set of songs, which goes round and round.

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::{BuildingKind, right_of};
use studio_town::club::{ROOMS, Stand, room_of};

use super::{FAINT, Noise, Placing};
use crate::land::Land;
use crate::math::smoothing;

/// Its name in the library, and a key that nothing else has.
pub const SOUND: &str = "party";
const KEY: u64 = 900;
/// It has so many beats a second (`BEAT` in remix.py has how many samples each takes), and a bar has so many.
pub const BEATS: f32 = 44_100.0 / 21_340.0;
pub const BAR: f32 = 4.0;
/// Further away than this nobody hears it, in metres.
const REACH: f32 = 260.0;
/// Where the loudspeakers beside the stage are, in the club's own axes.
const STAGE: Vec3 = vec3(-3.3, 1.6, 39.0);

/// For every room how loud it is there, in decibels, up to how many hertz one hears it,
/// and how much of the island's own noise its walls keep out.
const HEARD: [(f32, f32, f32); ROOMS] = [
    // The street and the garden: only what comes through walls and open doors.
    (3.0, 260.0, 0.0),
    (5.0, 900.0, 0.0),
    // The bar, the lounge, and the hall with the stairs.
    (9.0, 6000.0, 0.8),
    (7.0, 3800.0, 0.8),
    (10.0, 3200.0, 0.9),
    // Right in front of the loudspeakers.
    (15.5, 20_000.0, 1.0),
    (5.0, 520.0, 1.0),
    // The cinema, and the velvet room on the other side of the gallery.
    (6.0, 1300.0, 0.9),
    (9.0, 4500.0, 0.9),
    // On the roof one hears both the hall and the town.
    (4.5, 620.0, 0.1),
    (4.0, 400.0, 0.5),
];

#[derive(Default)]
pub struct Tune {
    club: Option<Stand>,
    /// How loud it is, the root of how clear, and how much is kept out.
    now: Option<Vec3>,
}

impl Tune {
    /// Looks for the closest club.
    pub fn look(&mut self, land: &Land, eye: Vec3) {
        let clubs = land.settled.lots.iter().filter(|it| it.kind == BuildingKind::NightClub).map(Stand::of);
        let close = clubs.map(|it| (it.away(eye), it)).filter(|it| it.0 < REACH);
        self.club = close.min_by(|a, b| a.0.total_cmp(&b.0)).map(|it| it.1);
    }

    /// What of it one hears, and how much of everything outside the walls keep out, from 0
    /// to 1.
    pub fn hear(&mut self, eye: Vec3, ahead: Vec2, seconds: f32) -> (Option<Noise>, f32) {
        let Some(stand) = &self.club else {
            self.now = None;
            return (None, 0.0);
        };
        let own = stand.own(eye);
        let away = stand.away(eye);
        let (mut level, mut clear, kept) = HEARD[room_of(own)];
        if away > 0.0 {
            // Half as loud whenever it is twice as far, and the bass carries furthest.
            level -= 20.0 * ((away + 14.0) / 14.0).log10();
            clear *= 14.0 / (0.2 * away + 14.0);
        }
        let goal = vec3(level, clear.sqrt(), kept);
        let now = self.now.map_or(goal, |it| it + (goal - it) * smoothing(seconds, 0.35));
        self.now = Some(now);
        let from = stand.matrix().transform_point3(STAGE) - eye;
        let way = vec2(from.x, from.z);
        // In the middle of the hall it comes from everywhere, and from far away from there.
        let focus = way.normalize_or_zero() * (0.25 + 0.5 * (away / 40.0).min(1.0)) * (way.length() / 9.0).min(1.0);
        let placing = Placing { level: now.x, side: focus.dot(right_of(ahead)), width: 1.0 - 0.8 * focus.length(), clear: now.y * now.y, pitch: 1.0 };
        ((placing.level > FAINT).then_some(Noise { key: KEY, sound: SOUND, placing }), now.z)
    }
}

/// Counts the beats of the music for all who move to it. It follows what the loudspeakers
/// play, and goes on by itself while they are silent.
#[derive(Clone, Copy, Debug, Default)]
pub struct Beat {
    count: f32,
    /// Where the music was the last time that somebody told it, in seconds.
    played: Option<f32>,
    /// Seconds since then.
    since: f32,
    found: bool,
}

impl Beat {
    pub fn count(&self) -> f32 {
        self.count
    }

    /// The music is so many seconds after its beginning right now, or silent.
    pub fn hear(&mut self, played: Option<f32>) {
        (self.played, self.since) = (played, 0.0);
        self.found &= played.is_some();
    }

    /// Goes on by some seconds. Whoever `watches` it must not see it jump.
    pub fn go_on(&mut self, seconds: f32, watched: bool) {
        self.count += BEATS * seconds;
        self.since += seconds;
        let Some(played) = self.played.filter(|_| self.since < 0.5) else { return };
        let off = (played + self.since) * BEATS - self.count;
        // Only where it is within a bar matters.
        let off = off - BAR * (off / BAR).round();
        if !self.found && !watched {
            self.count = (self.count + off).max(0.0);
        } else {
            // It catches up slowly, but never runs backwards.
            self.count += (off * smoothing(seconds, 0.8)).clamp(-0.3 * BEATS * seconds, 0.3 * BEATS * seconds);
        }
        self.found = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dancers_find_the_beat_and_keep_it() {
        for (starts, watched) in [(101.37, false), (55.1, true)] {
            let mut beat = Beat { count: 7.9, ..Beat::default() };
            let mut played = starts;
            let mut before = beat.count();
            for frame in 0..60 * 30 {
                // The loudspeakers tell in steps where they are.
                beat.hear(Some((played * 80.0_f32).floor() / 80.0));
                beat.go_on(1.0 / 60.0, watched);
                played += 1.0 / 60.0;
                let step = beat.count() - before;
                let unseen = frame == 0 && !watched;
                assert!(unseen || (0.0..0.05).contains(&step), "it jumps by {step}");
                before = beat.count();
            }
            let off = played * BEATS - beat.count();
            let off = off - BAR * (off / BAR).round();
            assert!(off.abs() < 0.06, "it is {off} beats off");
        }
    }

    #[test]
    fn without_music_it_goes_on_by_itself() {
        let mut beat = Beat::default();
        (0..600).for_each(|_| beat.go_on(1.0 / 60.0, true));
        assert!((beat.count() - 10.0 * BEATS).abs() < 0.01);
    }
}
