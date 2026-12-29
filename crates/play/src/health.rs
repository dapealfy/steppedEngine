//! His health: what takes some of it away, and what becomes of him once nothing is left, or once the police
//! have got hold of him. One sees that as in a film, then it gets dark, and he goes on in front of a clinic or of a
//! post of the police, with less money.

mod scene;

use glam::{Vec2, Vec3, Vec3Swizzles};
use rapier3d::prelude::*;
use studio_core::BuildingKind;
use studio_town::is_grand;

use crate::crash::Motion;
use crate::follow::View;
use crate::loose::Landed;
use crate::math::{approach, from_physics, heading_of, to_physics, turn_between};
use crate::person::DEEP;
use crate::rolling::Rolling;
use crate::{Class, Play, STEP};
use scene::Scene;

/// What comes at him on wheels hurts him from so many metres a second on, and takes all of his health
/// if it is so much faster than that.
const BUMPS: f32 = 3.0;
const RUNS_OVER: f32 = 17.0;
/// So far from the middle of him it touches him, in metres.
const TOUCHES: f32 = 0.46;
/// Whoever sits in a car feels it if that loses so many metres a second at once, in one step of the
/// physics, and so many more of them all together take all of his health. A car that hits a wall bounces back
/// and loses an eighth more than its speed: up to 30 km/h that is nothing, at 100 it takes less than a fifth, and
/// at 200 less than half. So no single crash is the end of him, and only several of the worst in a row are.
const JOLTS: f32 = 10.0;
const CRASHES: f32 = 120.0;
/// The same for whoever is thrown off a scooter.
const THROWN: [f32; 2] = [6.0, 30.0];
/// The same for whoever comes down from somewhere: off the roof of a single storey nothing happens to him, 5 m take a fifth
/// of his health and 10 m two thirds, and whoever falls 15 m is dead. From the third number on he does not stay
/// on his feet.
const FALLS: [f32; 3] = [8.0, 9.0, 9.0];
/// On a slope only as much of that counts as goes into it, but no less than this share. Water that he can only just stand
/// in takes the other one away.
const GLANCES: f32 = 0.6;
const SPLASHES: f32 = 0.35;
/// One sees how well he is until he has got so much of his health back.
const WELL: f32 = 0.98;
/// Seconds until it begins to get dark, by whether he has been arrested, how long that takes and how long it takes to
/// get light again, and for how many it stays dark at least and at most until everything is there at the other place.
/// Whoever watches may cut it short so many seconds after the word has come.
const BEFORE: [f32; 2] = [5.6, 5.4];
const DARKENS: [f32; 2] = [1.7, 1.1];
const DARK: [f32; 2] = [1.6, 9.0];
const SHORTEST: f32 = 0.8;
/// Whoever shoots at him from so far away, in metres, throws him back so fast as he dies, in metres a second, and he
/// goes over backwards, in radians a second.
const SHOT_FROM: f32 = 45.0;
const THROWS: (f32, f32) = (1.5, 1.3);
/// Whoever is arrested turns his back to the officer, no faster than that in radians a second, and puts
/// his hands there after so many seconds and within so many.
const YIELDS: f32 = 2.8;
const CUFFS: [f32; 2] = [0.7, 0.6];
/// The place where he goes on is at least so far away, in metres.
const AWAY: f32 = 40.0;
/// How loud the blow is that comes with the word, in decibels.
const TOLLS: f32 = 6.0;
/// What it costs him: a share of what he has, and at least and at most so much.
const COSTS: [(f32, i64, i64); 2] = [(0.10, 20_000, 250_000), (0.15, 40_000, 500_000)];

/// What becomes of him.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Dies,
    IsArrested,
}

/// It is over with him for this time.
pub(crate) struct Ending {
    how: End,
    since: f32,
    /// Seconds since he is at the other place, and what it has cost him.
    there: Option<f32>,
    cost: i64,
    dark: f32,
    scene: Scene,
}

/// What one sees of that: what it is, how dark the picture is from 0 to 1, for how many seconds it has
/// been like that and for how many the word has stood there that says it, which is less than 0 before that, and
/// what it has cost him once that is known.
#[derive(Clone, Copy, Debug)]
pub struct Over {
    pub how: End,
    pub since: f32,
    pub word: f32,
    pub dark: f32,
    pub cost: Option<i64>,
}

impl Ending {
    /// How fast the world goes on.
    fn tempo(&self) -> f32 {
        if self.there.is_none() { scene::pace(self.how, self.since) } else { 1.0 }
    }
}

impl Play {
    /// How well he is, from 0 to 1.
    pub(crate) fn has_left(&self) -> f32 {
        self.streets.as_ref().map_or(1.0, |it| it.encounter().health())
    }

    /// The same while it matters: something has hurt him, the police are after him, or somebody fights with him.
    pub fn health(&self) -> Option<f32> {
        let fights = self.streets.as_ref().is_some_and(|it| it.is_fighting());
        (self.has_left() < WELL || self.police.is_after_him() || fights || self.ending.is_some()).then(|| self.has_left())
    }

    /// What has become of him, if it is over for this time.
    pub fn ending(&self) -> Option<Over> {
        self.ending.as_ref().map(|it| Over { how: it.how, since: it.since, word: it.since - scene::word(it.how), dark: it.dark, cost: it.there.map(|_| it.cost) })
    }

    /// How fast the world goes on: slower while one sees how it ends.
    pub fn tempo(&self) -> f32 {
        self.ending.as_ref().map_or(1.0, Ending::tempo)
    }

    /// How much of its colours the picture has lost by then, from 0 to 1, and beyond that how far all of it has turned as
    /// red as blood, up to 2.
    pub fn drained(&self) -> f32 {
        self.ending.as_ref().filter(|it| it.there.is_none()).map_or(0.0, |it| {
            let reddens = if it.how == End::Dies { it.dark } else { 0.0 };
            scene::drains(it.how, it.since).max((2.5 * reddens).min(1.0)) + (2.5 * reddens - 1.0).clamp(0.0, 1.0)
        })
    }

    /// How the camera looks at that, and so many metres away is what is sharp, and so unsharp is what is far behind it.
    pub(crate) fn seen_ending(&self) -> Option<(View, Option<(f32, f32)>)> {
        let it = self.ending.as_ref().filter(|it| it.there.is_none())?;
        Some((it.scene.view?, it.scene.sharp))
    }

    /// Whether anything can hurt him right now.
    fn can_be_hurt(&self) -> bool {
        self.started && self.ending.is_none() && self.autopilot.is_none() && !self.is_filmed()
    }

    /// He loses so much of his health.
    pub(crate) fn hurts(&mut self, much: f32) {
        if much > 0.0 && self.can_be_hurt() {
            self.streets.iter_mut().for_each(|it| it.hurts_him(much));
        }
    }

    /// For looking at how it ends: he loses all of his health.
    pub fn dies(&mut self) {
        self.hurts(1.0);
    }

    /// Right before the physics moves on: something on wheels knocks him down.
    pub(crate) fn runs_over(&mut self, cars: &[Rolling]) {
        let boards = self.boarding.as_ref().is_some_and(|it| it.active());
        if !self.can_be_hurt() || self.is_down() || self.driving.is_some() || self.is_aboard() || self.deck.is_some() || boards || self.is_climbing() || self.is_surfing() {
            return;
        }
        let (feet, place) = (self.person.feet, self.person.feet.xz());
        let velocity = self.person.velocity.xz();
        let hits = |car: &Rolling| {
            if (car.level - feet.y).abs() > 1.4 || car.place.distance(place) > 8.0 {
                return None;
            }
            let out = (0..=2).find_map(|step| {
                let time = step as f32 * STEP;
                car.after(time).out(place + velocity * time, TOUCHES)
            })?;
            let out = out.normalize_or_zero();
            let comes = car.at(place).dot(out);
            // Whoever runs into one that stands there only stops.
            Some(comes - velocity.dot(out)).filter(|closes| *closes > BUMPS && comes > 0.7 * BUMPS)
        };
        let Some(speed) = cars.iter().filter_map(hits).max_by(f32::total_cmp) else { return };
        self.hurts((speed - BUMPS) / RUNS_OVER);
        // The rest is up to whatever hits him.
        self.hurl(None, (self.person.velocity, Vec3::ZERO));
    }

    /// After the physics has moved on: the car that he sits in, which moved like `before`, has crashed.
    pub(crate) fn is_shaken(&mut self, before: &[Motion]) {
        let Some((car, before)) = self.driving.and_then(|it| self.cars.get(it).zip(before.get(it))) else { return };
        let jolt = self.around.world.bodies.get(car.body).map_or(0.0, |it| (from_physics(it.linvel()) - before.velocity).length());
        self.feels.jolts(jolt);
        if matches!(car.kind.class, Class::Car | Class::Aircraft) {
            self.hurts((jolt - JOLTS) / CRASHES);
        }
    }

    /// Something has thrown him off a scooter that has lost so many metres a second.
    pub(crate) fn is_thrown_off(&mut self, lost: f32) {
        self.feels.shake(1.0, 0.8, 0.4);
        self.hurts((lost - THROWN[0]) / THROWN[1]);
    }

    /// He comes down on his feet from somewhere, who went like that right before.
    pub(crate) fn comes_down(&mut self, velocity: Vec3) {
        let falls = -velocity.y;
        self.feels.lands(falls);
        if falls < FALLS[0] || !self.can_be_hurt() {
            return;
        }
        // Whoever comes down on a steep slope goes on along it.
        let into = self.points_up().map_or(falls, |up| -velocity.dot(up)).clamp(GLANCES * falls, falls);
        let speed = into * (1.0 - SPLASHES * (self.person.wet(&self.around.land) / DEEP).min(1.0));
        self.is_stopped(speed);
        if speed > FALLS[2] {
            if let Some(hearing) = &mut self.hearing {
                hearing.land([Landed { at: self.person.feet, hard: speed, mass: 60.0, plastic: true }]);
            }
            self.hurl(None, (self.person.velocity.with_y(-0.2 * speed), self.person.velocity.cross(Vec3::NEG_Y) * 0.4));
        }
    }

    /// The ground ends his fall, so many metres a second fast.
    pub(crate) fn is_stopped(&mut self, speed: f32) {
        self.hurts((speed - FALLS[0]) / FALLS[1]);
    }

    /// Which way the ground points that he has just come down on.
    fn points_up(&self) -> Option<Vec3> {
        let ray = Ray::new(to_physics(self.person.feet + Vec3::Y * 0.4), Vector::new(0.0, -1.0, 0.0));
        let (_, hit) = self.around.world.cast_ray_and_get_normal(&ray, 1.6, true, QueryFilter::only_fixed().exclude_sensors())?;
        Some(from_physics(hit.normal)).filter(|it| it.y > 0.05)
    }

    /// Once a frame: whether it is over with him, and what comes after that. Whoever watches may be in a hurry.
    pub(crate) fn tend_health(&mut self, seconds: f32, hurries: bool) {
        if self.ending.is_none() {
            if self.is_held_fast() {
                self.ends(End::IsArrested);
            } else if self.can_be_hurt() && self.has_left() <= 0.0 {
                self.ends(End::Dies);
            }
            return;
        }
        if self.story.as_ref().is_some_and(|it| it.leads()) {
            self.ending = None;
            return;
        }
        let Some(mut it) = self.ending.take() else { return };
        // Whoever watches has no slower seconds.
        let real = seconds / it.tempo();
        let speaks = it.since < scene::word(it.how);
        it.since += real;
        if speaks && it.since >= scene::word(it.how) {
            self.pocket.sound(crate::hearing::TOLL, TOLLS);
        }
        if let Some(body) = &mut self.body {
            let cuffed = it.how == End::IsArrested && it.there.is_none() && it.since > CUFFS[0];
            body.cuffed = if cuffed { approach(body.cuffed, 1.0, seconds / CUFFS[1]) } else { 0.0 };
        }
        match &mut it.there {
            None => {
                if it.since > BEFORE[it.how as usize] || hurries && it.since > scene::word(it.how) + SHORTEST {
                    it.since = it.since.max(BEFORE[it.how as usize]);
                    it.dark = approach(it.dark, 1.0, real / DARKENS[0]);
                }
                self.films_the_end(&mut it.scene, it.how, it.since, real);
                if it.dark >= 1.0 {
                    it.cost = self.goes_on_elsewhere(it.how);
                    it.there = Some(0.0);
                }
            }
            Some(there) => {
                *there += seconds;
                let ready = self.is_there();
                if it.dark >= 1.0 && *there > DARK[0] && (ready || *there > DARK[1]) {
                    // Now that there is more than the bare ground he stands on that.
                    let (at, facing) = (self.person.feet.xz(), self.person.facing);
                    self.put_down(at, facing);
                    it.dark = 0.999;
                } else if it.dark < 1.0 {
                    it.dark = approach(it.dark, 0.0, seconds / DARKENS[1]);
                }
                if it.dark <= 0.0 {
                    return;
                }
            }
        }
        self.ending = Some(it);
    }

    /// How fast he turns his back to whoever arrests him, in radians a second to the right.
    pub(crate) fn yields(&self) -> Option<f32> {
        self.ending.as_ref().filter(|it| it.how == End::IsArrested && it.there.is_none())?;
        let away = heading_of(self.person.feet - self.captor()?);
        Some((5.0 * turn_between(self.person.facing, away)).clamp(-YIELDS, YIELDS))
    }

    /// Whether he lies there for good, or the police have him: then he does nothing any more.
    pub(crate) fn is_over(&self) -> bool {
        self.ending.is_some()
    }

    fn ends(&mut self, how: End) {
        // Nothing stays in his hands.
        self.carry(None);
        self.pocket.phone.put_away();
        if how == End::Dies && self.driving.is_none() && !self.is_down() && !self.is_aboard() {
            // Whoever has shot him throws him back.
            let feet = self.person.feet;
            let from = self.police.officers().filter(|it| it.distance(feet) < SHOT_FROM).min_by(|a, b| a.distance(feet).total_cmp(&b.distance(feet)));
            let back = from.map_or(Vec3::ZERO, |it| (feet - it).with_y(0.0).normalize_or_zero());
            self.hurl(None, (self.person.velocity * 0.6 + back * THROWS.0, Vec3::Y.cross(back) * THROWS.1));
        }
        self.ending = Some(Ending { how, since: 0.0, there: None, cost: 0, dark: 0.0, scene: Scene::default() });
    }

    /// He is somewhere else from now on, as well as before. Returns what that has cost him.
    fn goes_on_elsewhere(&mut self, how: End) -> i64 {
        let here = self.focus().0.xz();
        self.stand_up();
        self.lose_the_police();
        let (place, facing) = self.recovers_at(here, how).unwrap_or((here, self.person.facing));
        self.put_down(place, facing);
        if let Some(body) = &mut self.body {
            body.appear(&self.person);
        }
        self.expression.soot = 0.0;
        if let Some(streets) = &mut self.streets {
            streets.begin_anew();
        }
        self.cuts = true;
        let (share, least, most) = COSTS[how as usize];
        let own = self.pocket.purse.rusos();
        let cost = crate::purse::coins((own as f32 * share).clamp(least as f32, most as f32)).min(own);
        let paid = self.pocket.purse.pay(if how == End::Dies { "Clinic" } else { "Fine" }, cost);
        if paid { cost } else { 0 }
    }

    /// In front of the closest clinic or post of the police that is not right here, and which way he
    /// looks there.
    fn recovers_at(&self, here: Vec2, how: End) -> Option<(Vec2, f32)> {
        let offices = || self.around.land.settled.lots.iter().filter(|it| it.kind == BuildingKind::Office && it.front.distance(here) > AWAY);
        // The police have the grand ones.
        let closest = |grand: Option<bool>| {
            let fits = offices().filter(|it| grand.is_none_or(|grand| is_grand(it) == grand));
            fits.min_by(|a, b| a.front.distance_squared(here).total_cmp(&b.front.distance_squared(here)))
        };
        let lot = closest(Some(how == End::IsArrested)).or_else(|| closest(None))?;
        let way = -lot.into;
        // On the pavement in front of it.
        Some((lot.front + way * (0.5 * lot.verge).min(1.5), heading_of(Vec3::new(way.x, 0.0, way.y))))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Vec3, vec3};
    use studio_core::Swell;

    use crate::car::tests::{Faults, makes};
    use crate::fire::tests::{run, world};
    use crate::{Land, Make, Play};

    /// He falls from so many metres above the ground, on his feet or head over heels. Tells how much of his health that
    /// takes, and whether it is the end of him.
    fn falls(play: &mut Play, high: f32, tumbles: bool) -> (f32, bool) {
        play.driving = None;
        while play.is_down() {
            run(play, 0.5, |_| ());
        }
        play.streets.iter_mut().for_each(|it| it.begin_anew());
        play.person.put(vec3(60.0, high, 60.0), 0.0);
        if tumbles {
            play.hurl(None, (Vec3::ZERO, Vec3::X * 0.6));
        }
        let (mut least, mut over) = (1.0_f32, false);
        run(play, 5.0, |play| {
            least = least.min(play.has_left());
            over |= play.ending().is_some();
        });
        (1.0 - least, over)
    }

    #[test]
    fn whoever_falls_from_high_up_is_hurt_or_dead() {
        let mut faults = Faults::default();
        let mut play = world(&Make::stand_in(), true);
        if play.streets.is_none() {
            return;
        }
        // From the roof of a car or of a single storey nothing happens. More than that hurts, and 16 m are the end.
        let cases = [
            (1.5, false, 0.0..0.001),
            (3.0, false, 0.0..0.001),
            (5.0, false, 0.12..0.30),
            (6.4, false, 0.26..0.48),
            (10.0, false, 0.55..0.85),
            (1.0, true, 0.0..0.001),
            (8.0, true, 0.30..0.75),
        ];
        for (high, tumbles, takes) in cases {
            let (took, over) = falls(&mut play, high, tumbles);
            println!("{high} m, head over heels: {tumbles}: {took:.2} of his health");
            faults.unless(takes.contains(&took) && !over, || format!("{high} m (head over heels: {tumbles}) take {took:.2}, and it is over: {over}"));
        }
        let (took, over) = falls(&mut play, 16.0, false);
        faults.unless(over, || format!("16 m only take {took:.2}"));
    }

    #[test]
    fn deep_water_catches_him() {
        let mut play = world(&Make::stand_in(), true);
        if play.streets.is_none() {
            return;
        }
        let land = play.around.land.clone();
        let (heights, roads, settled) = (land.heights.clone(), land.roads.clone(), land.settled.clone());
        play.around.land = Arc::new(Land { heights, roads, settled, sea: Some(5.0), pools: Vec::new(), swell: Swell::default() });
        for tumbles in [false, true] {
            let (took, over) = falls(&mut play, 21.0, tumbles);
            assert!(took < 0.001 && !over, "it takes {took} of his health, head over heels: {tumbles}");
        }
    }

    #[test]
    fn no_single_crash_in_a_car_is_the_end_of_him() {
        let mut faults = Faults::default();
        let makes = makes();
        let fastest = makes.iter().max_by(|a, b| a.kind.top.total_cmp(&b.kind.top));
        for make in makes.iter().take(2).chain(fastest) {
            let (name, top) = (make.kind.name, 3.6 * make.kind.top);
            let mut play = world(make, true);
            if play.streets.is_none() {
                return;
            }
            let mut crashes = |speed: f32, well: bool| {
                if well {
                    play.streets.iter_mut().for_each(|it| it.begin_anew());
                }
                let before = play.has_left();
                let remove = play.crash_test(speed / 3.6, 0.0, false);
                run(&mut play, 1.0, |_| ());
                remove(&mut play);
                (before - play.has_left(), play.ending().is_some())
            };
            // Kilometres an hour, and how much of his health that takes.
            for (speed, takes) in [(30.0, 0.0..0.001), (65.0, 0.04..0.15), (100.0, 0.12..0.20), (200.0, 0.35..0.50), (top, 0.1..0.60)] {
                let (took, over) = crashes(speed, true);
                println!("{name}: {took:.2} of his health at {speed:.0} km/h");
                faults.unless(takes.contains(&took) && !over, || format!("{name}: {speed:.0} km/h take {took:.2} of his health"));
            }
            // Several in a row are too much all the same.
            let count = 1 + (0..9).take_while(|it| !crashes(200.0, *it == 0).1).count();
            faults.unless((3..=4).contains(&count), || format!("{name}: he dies of crash number {count} at 200 km/h"));
        }
    }
}
