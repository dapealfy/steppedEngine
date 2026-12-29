//! What somebody feels in his hands who plays with a controller: how strongly it shakes. Its left grip is there for
//! whatever is heavy and slow, such as a crash, and the right one for what is light and quick, such as wheels that slide.
//! To make it shake is up to others.

use glam::{Vec2, vec2};

use crate::Play;

/// A shake is as strong as it was at first for this share of its time, and then fades away.
const STAYS: f32 = 0.35;
/// What somebody sits in shakes him from so many metres a second on that it loses in one step of the physics, and with
/// so many more of them as hard as anything can.
const JOLTS: (f32, f32) = (0.8, 11.0);
/// Whoever comes down on his feet feels it from so many metres a second on, and with so many more as hard as he can.
const LANDS: (f32, f32) = (3.4, 7.0);
/// An explosion shakes him from so far away, in metres.
const BLASTS: f32 = 60.0;

struct Shake {
    strong: Vec2,
    lasts: f32,
    since: f32,
}

#[derive(Default)]
pub(crate) struct Feels {
    shakes: Vec<Shake>,
    /// How strongly it shakes for as long as something goes on: the ground below his wheels, a fish at his line, or
    /// blades that hit a wall.
    goes_on: Vec2,
    /// How well he was in the frame before, and for how long the row of his blows would have gone on.
    health: f32,
    row: f32,
}

impl Feels {
    /// Both grips shake that strongly, from 0 to 1, for so many seconds.
    pub fn shake(&mut self, left: f32, right: f32, lasts: f32) {
        let strong = vec2(left, right).clamp(Vec2::ZERO, Vec2::ONE);
        // What the physics tells step by step is one blow.
        self.shakes.retain(|it| it.since > 0.0 || it.strong.cmpgt(strong).any());
        self.shakes.push(Shake { strong, lasts, since: 0.0 });
    }

    /// What he sits in has lost so many metres a second at once.
    pub fn jolts(&mut self, speed: f32) {
        if speed > JOLTS.0 {
            let hard = ((speed - JOLTS.0) / JOLTS.1).min(1.0).sqrt();
            self.shake(0.2 + 0.8 * hard, 0.1 + 0.6 * hard, 0.12 + 0.38 * hard);
        }
    }

    /// He comes down on his feet, so many metres a second fast.
    pub fn lands(&mut self, speed: f32) {
        if speed > LANDS.0 {
            let hard = ((speed - LANDS.0) / LANDS.1).min(1.0);
            self.shake(0.25 + 0.6 * hard, 0.1 + 0.3 * hard, 0.12 + 0.2 * hard);
        }
    }

    /// Something explodes so far away from him, so many times as strongly as a car.
    pub fn blast(&mut self, away: f32, strong: f32) {
        let hard = strong.sqrt() * (1.0 - away / BLASTS).max(0.0);
        if hard > 0.05 {
            self.shake(hard, 0.7 * hard, 0.35 + 0.6 * hard);
        }
    }

    fn now(&self) -> Vec2 {
        let fades = |it: &Shake| it.strong * ((1.0 - it.since / it.lasts) / (1.0 - STAYS)).clamp(0.0, 1.0);
        self.shakes.iter().map(fades).fold(self.goes_on, Vec2::max)
    }

    /// A frame later he is that well, his blows are a row for so long, and that goes on.
    fn go_on(&mut self, (health, row): (f32, f32), goes_on: Vec2, seconds: f32) {
        self.shakes.iter_mut().for_each(|it| it.since += seconds);
        self.shakes.retain(|it| it.since < it.lasts);
        let lost = self.health - health;
        if lost > 0.004 {
            self.shake(0.4 + 2.0 * lost, 0.55 + 1.5 * lost, 0.18 + 0.5 * lost);
        }
        // It only gets longer again when one of them has landed.
        if row > self.row {
            self.shake(0.35, 0.5, 0.11);
        }
        (self.health, self.row, self.goes_on) = (health, row, goes_on);
    }
}

impl Play {
    /// How strongly his controller shakes right now, the left grip and the right one, from 0 to 1.
    pub fn shakes(&self) -> Vec2 {
        // A film only plays.
        if self.story.as_ref().is_some_and(|it| it.leads()) { Vec2::ZERO } else { self.feels.now() }
    }

    /// Once a frame.
    pub(crate) fn tend_feels(&mut self, seconds: f32) {
        let own = self.streets.as_ref().map_or((1.0, 0.0), |it| (it.encounter().health(), it.encounter().row()));
        let (rough, slides) = self.hearing.as_ref().filter(|_| self.driving.is_some()).map_or((0.0, 0.0), |it| it.wheels());
        let tugs = self.fishing.tugs();
        if self.pocket.has_rung() {
            self.feels.shake(0.0, 0.45, 0.3);
        }
        // The blades of his helicopter hit something.
        let hits = self.driving.map_or(0.0, |it| self.cars[it].flight.hits);
        // A wave comes down over him and his surfboard.
        let covered = f32::from(self.surf_rush().is_some_and(|it| it.covered));
        let goes_on = vec2(0.24 * rough, 0.12 * rough + 0.3 * slides).max(vec2(0.25, 0.6) * tugs).max(vec2(0.6, 0.8) * hits).max(vec2(0.22, 0.30) * covered);
        // Whoever watches how it ends has no slower seconds.
        self.feels.go_on(own, goes_on, seconds / self.tempo());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 60.0;
    const WELL: (f32, f32) = (1.0, 0.0);

    fn feels() -> Feels {
        Feels { health: 1.0, ..Feels::default() }
    }

    #[test]
    fn a_harder_crash_shakes_him_more_and_for_longer() {
        let lasts = |speed: f32| {
            let mut feels = feels();
            feels.jolts(speed);
            let (strong, mut frames) = (feels.now().x, 0);
            while feels.now() != Vec2::ZERO {
                feels.go_on(WELL, Vec2::ZERO, FRAME);
                frames += 1;
            }
            (strong, frames)
        };
        // To brake is no crash.
        assert_eq!(lasts(0.3), (0.0, 0));
        let (soft, hard) = (lasts(2.0), lasts(14.0));
        assert!(soft.0 > 0.2 && soft.0 < 0.7 * hard.0 && hard.0 <= 1.0, "{soft:?} {hard:?}");
        assert!(soft.1 < hard.1 && hard.1 < 40, "{soft:?} {hard:?}");
    }

    #[test]
    fn many_steps_of_one_crash_are_one_blow() {
        let mut feels = feels();
        (0..4).for_each(|step| feels.jolts(3.0 + step as f32));
        assert_eq!(feels.shakes.len(), 1);
        let strong = feels.now();
        feels.jolts(1.0);
        assert_eq!(feels.now(), strong);
    }

    #[test]
    fn he_feels_it_when_he_is_hurt_and_when_he_strikes() {
        let mut feels = feels();
        feels.go_on((0.8, 0.0), Vec2::ZERO, FRAME);
        assert!(feels.now().min_element() > 0.6);
        (0..60).for_each(|_| feels.go_on((0.8, 0.0), Vec2::ZERO, FRAME));
        assert_eq!(feels.now(), Vec2::ZERO);
        // To get well again is not felt, and neither is it when the row ends.
        feels.go_on((0.9, 0.95), Vec2::ZERO, FRAME);
        assert!(feels.now().y > 0.0 && feels.now().max_element() <= 0.5);
        (0..60).for_each(|step| feels.go_on((0.9, 0.95 - step as f32 * FRAME), Vec2::ZERO, FRAME));
        assert_eq!(feels.now(), Vec2::ZERO);
    }

    #[test]
    fn what_goes_on_shakes_until_it_ends() {
        let mut feels = feels();
        (0..200).for_each(|_| feels.go_on(WELL, vec2(0.2, 0.1), FRAME));
        assert_eq!(feels.now(), vec2(0.2, 0.1));
        feels.go_on(WELL, Vec2::ZERO, FRAME);
        assert_eq!(feels.now(), Vec2::ZERO);
        // And far away nobody feels an explosion.
        feels.blast(90.0, 1.0);
        assert_eq!(feels.now(), Vec2::ZERO);
        feels.blast(6.0, 1.0);
        assert!(feels.now().x > 0.8);
    }
}
