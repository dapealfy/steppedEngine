//! Helps whoever aims with a stick, which is far less exact than a mouse. As he raises a weapon, the view glides over
//! to whoever is closest to its middle. After that it goes a part of the way along with them, and turns slower while
//! they are in its middle. The player can always turn away from them, and with a mouse nothing of this happens.

use glam::{Vec2, Vec3, vec2};

use super::Class;
use super::shot::Struck;
use crate::door::ease;
use crate::math::{heading_of, smoothing, turn_between};
use crate::{Controls, Play};

/// Somebody may be so far from the middle of the picture for that, in radians, and so far away, in metres.
const WIDE: f32 = 0.26;
const FAR: f32 = 60.0;
/// In so many seconds or so the view is with them, and it glides for so long at most.
const GLIDES: (f32, f32) = (0.06, 0.36);
/// Whoever turns the view faster than this himself, in radians a second, is not brought anywhere.
const FLICKS: f32 = 0.9;
/// Such a share of the way the view goes along with them, and as much slower it turns on them.
const ALONG: f32 = 0.55;
const SLOWER: f32 = 0.5;
/// Half as wide as somebody is, and so far below the middle of their head he aims at them, in metres.
const HALF: f32 = 0.27;
const CHEST: f32 = 0.42;
/// Of those who are the closest to the middle so many are looked at, whether he could hit them.
const TRIES: usize = 4;

/// Somebody whom he could hit, as he sees them: their number, which way they are, as a heading and an angle above the
/// horizon, and half of how wide they are there, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    number: u32,
    way: Vec2,
    half: f32,
}

/// What the view does by itself while he aims.
#[derive(Default)]
pub(super) struct Lock {
    /// Seconds since he has begun to aim, or since the view would have been there.
    since: Option<f32>,
    /// Who was there in the frame before.
    before: Option<Seen>,
}

impl Lock {
    /// How far the view turns in a frame in which the player turns it that far, if it looks there now.
    fn turns(&mut self, aim: Vec2, seen: Option<Seen>, look: Vec2, seconds: f32) -> Vec2 {
        let since = self.since.map_or(0.0, |it| it + seconds);
        let since = if look.length() > FLICKS * seconds { since.max(GLIDES.1) } else { since };
        self.since = Some(since);
        let before = std::mem::replace(&mut self.before, seen);
        let Some(seen) = seen else { return look };
        let off = apart(aim, seen.way);
        if since < GLIDES.1 {
            return look + off * smoothing(seconds, GLIDES.0);
        }
        let near = 1.0 - ease(seen.half, 3.0 * seen.half, off.length());
        let goes = before.filter(|it| it.number == seen.number).map_or(Vec2::ZERO, |it| apart(it.way, seen.way));
        look * (1.0 - SLOWER * near) + goes * ALONG * near
    }
}

/// Which way a place is, as a heading and an angle above the horizon.
fn way_to(from: Vec3, place: Vec3) -> Vec2 {
    let (to, flat) = (place - from, (place - from).with_y(0.0));
    vec2(heading_of(flat), to.y.atan2(flat.length()))
}

fn apart(from: Vec2, to: Vec2) -> Vec2 {
    vec2(turn_between(from.x, to.x), to.y - from.y)
}

impl Play {
    /// How far the view turns in this frame.
    pub(crate) fn turns_view(&mut self, controls: &Controls, seconds: f32) -> Vec2 {
        let look = self.turns_slower(controls.look);
        let aims = controls.arms.aims && controls.arms.stick && self.can_aim();
        if !aims || self.arm_in_hand().is_none_or(|it| it.class() == Class::Grenade) {
            self.weapon.lock = Lock::default();
            return look;
        }
        let seen = self.closest_to_aim();
        self.weapon.lock.turns(self.follow.aim, seen, look, seconds)
    }

    /// Whoever is the closest to the middle of what he sees and could be hit from there.
    fn closest_to_aim(&self) -> Option<Seen> {
        let (eye, aim) = (self.follow.view().eye, self.follow.aim);
        let mut near: Vec<(f32, Vec3, Seen)> = (self.streets.as_ref()?.heads())
            .filter_map(|(number, head)| {
                let chest = head - CHEST * Vec3::Y;
                let far = chest.distance(eye);
                let seen = Seen { number, way: way_to(eye, chest), half: HALF / far.max(1.0) };
                let off = apart(aim, seen.way).length();
                (far < FAR && off < WIDE).then_some((off + 0.001 * far, chest, seen))
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let free = |chest: Vec3, number: u32| {
            // Nothing between the camera and him is in the way.
            let way = (chest - eye).normalize_or_zero();
            let from = eye + way * ((self.person.feet + 1.45 * Vec3::Y - eye).dot(way).max(0.0) + 0.35);
            self.strikes(from, way, FAR + 5.0).is_some_and(|it| matches!(it.what, Struck::Somebody(who, _) if who == number))
        };
        near.into_iter().take(TRIES).find(|it| free(it.1, it.2.number)).map(|it| it.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;

    fn there(x: f32) -> Option<Seen> {
        Some(Seen { number: 3, way: vec2(x, 0.02), half: 0.02 })
    }

    #[test]
    fn the_view_glides_over_to_them_as_he_raises_it() {
        // Also across north, where headings begin anew.
        for (from, to) in [(0.0, 0.2), (6.2, 0.05)] {
            let (mut lock, mut aim) = (Lock::default(), vec2(from, 0.0));
            let first = lock.turns(aim, there(to), Vec2::ZERO, FRAME);
            assert!(first.x > 0.0 && first.x < 0.08, "{first}");
            aim += first;
            for _ in 0..30 {
                aim += lock.turns(aim, there(to), Vec2::ZERO, FRAME);
            }
            assert!(apart(aim, vec2(to, 0.02)).length() < 0.004, "it stays at {aim}");
        }
    }

    #[test]
    fn whoever_turns_away_is_let_go() {
        let mut lock = Lock::default();
        let flick = vec2(3.0 * FRAME, 0.0);
        // They are on his left, and he turns to the right.
        assert_eq!(lock.turns(Vec2::ZERO, there(-0.2), flick, FRAME), flick);
        assert_eq!(lock.turns(flick, there(-0.2), Vec2::ZERO, FRAME), Vec2::ZERO);
    }

    #[test]
    fn it_turns_slower_on_them_and_goes_along_a_part_of_the_way() {
        let mut lock = Lock { since: Some(1.0), before: there(0.0) };
        let look = vec2(0.01, 0.0);
        assert!((lock.turns(vec2(0.0, 0.02), there(0.0), look, FRAME) - look * SLOWER).length() < 1e-6);
        let goes = lock.turns(vec2(0.0, 0.02), there(0.01), Vec2::ZERO, FRAME);
        assert!((goes.x - 0.01 * ALONG).abs() < 1e-6, "{goes}");
        // Somebody else at the same place is not the same one, and far beside them nothing helps.
        let other = there(0.02).map(|it| Seen { number: 4, ..it });
        assert_eq!(lock.turns(vec2(0.02, 0.02), other, Vec2::ZERO, FRAME), Vec2::ZERO);
        assert_eq!(lock.turns(vec2(0.5, 0.02), other, look, FRAME), look);
    }
}
