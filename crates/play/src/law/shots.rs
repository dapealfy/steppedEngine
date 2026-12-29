//! Shots of the police. From the third level on officers on foot stop some way before him, aim, and shoot
//! at him, as long as they see him and nothing firm stands in between. Whoever runs is harder to hit, and
//! whoever sits in a car is safer. Whoever stands quite still for a moment gives himself up, in a car as
//! well: then they come and arrest him instead.

use glam::{Vec3, Vec3Swizzles, vec3};
use studio_core::Lamp;
use studio_town::mesh::{Kit, Paint, look};
use studio_town::{Mesh, police};

use super::{Known, Police};
use crate::Play;
use crate::crowd::Officer;
use crate::math::way_of;
use crate::traffic::SHOTS;
use crate::water::{Splasher, Spray, Stuff};

/// From which level on they shoot.
pub(super) const FROM: usize = 3;
/// They do so from so close to so far away, in metres, and go on with it a little closer and further away.
const REACH: [f32; 2] = [4.5, 24.0];
const KEEPS: [f32; 2] = [3.0, 30.0];
/// From the third level on: seconds between two shots of the same officer, how likely one of them hits
/// somebody close by who stands still, and how much of his health that takes.
const MEANS: [[f32; 3]; 3] = [[1.30, 0.34, 0.07], [1.05, 0.42, 0.085], [0.85, 0.50, 0.10]];
/// Seconds that they aim before the first one.
pub(super) const AIMS: f32 = 0.85;
/// What is left of that for whoever runs, and for whoever sits in something with walls.
const RUNS: f32 = 0.5;
const SITS: f32 = 0.4;
/// So far a bullet goes at most, in metres, and so many of them in a second, as one sees it.
const GOES: f32 = 80.0;
const FAST: f32 = 260.0;
/// Below this there is no water for sparks to fall into.
const DRY: f32 = -1.0e6;
/// How long the streak is that one sees of it, and for how many seconds the muzzle flashes.
const STREAK: f32 = 5.0;
const FLASH: f32 = 0.055;

/// A bullet on its way, or one that has just got there.
pub(crate) struct Shot {
    pub from: Vec3,
    pub to: Vec3,
    pub since: f32,
    /// How large the fire is that comes out of the muzzle with it, which is 1 for that of a pistol.
    pub fire: f32,
}

impl Shot {
    /// Whether nothing of it is to be seen any more.
    pub(crate) fn is_over(&self) -> bool {
        self.since >= FLASH.max(self.from.distance(self.to) / FAST)
    }

    /// Draws the streak of it that one sees, and that fire.
    pub(crate) fn show(&self, mesh: &mut Mesh, eye: Vec3) {
        let lit = |colour: [u8; 3], power: u8| Paint::new(look::NEON, colour).with([0, power, 1]).aged(0.0);
        let far = self.from.distance(self.to);
        let way = (self.to - self.from).normalize_or(Vec3::Z);
        let ends = (self.since * FAST).min(far);
        let begins = (ends - STREAK).max(0.0);
        if ends > begins + 0.2 {
            ribbon(mesh, [self.from + way * begins, self.from + way * ends], eye, 0.011, lit([255, 214, 150], 200));
        }
        if self.since < FLASH && self.fire > 0.0 {
            // Four tongues of fire around the muzzle, and the longest one straight ahead.
            let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
            let up = side.cross(way);
            for (toward, long) in [(way, 0.34), (way + 0.8 * side, 0.15), (way - 0.8 * side, 0.15), (way + 0.8 * up, 0.17)] {
                let ends = self.from + toward.normalize_or(way) * long * self.fire;
                ribbon(mesh, [self.from, ends], eye, 0.034 * self.fire, lit([255, 190, 96], 255));
            }
        }
    }

    /// The light that the fire throws around it.
    pub(crate) fn light(&self) -> Option<Lamp> {
        let lit = self.since < FLASH && self.fire > 0.0;
        lit.then(|| Lamp { starts: Lamp::ALWAYS, haze: 0.0, ..Lamp::new(self.from, Lamp::WARM * 26.0 * self.fire, 14.0) })
    }
}

/// A bullet has hit something firm there, and dust or sparks come `back` from it.
pub(crate) fn splinters(splasher: &mut Splasher, at: Vec3, back: Vec3, metal: bool) {
    let mut toss = |stuff: Stuff, fast: [f32; 2], size: [f32; 2], lasts: [f32; 2]| {
        let aside = vec3(splasher.between(-1.0, 1.0), splasher.between(-0.3, 1.0), splasher.between(-1.0, 1.0));
        let velocity = (back + 0.8 * aside) * splasher.between(fast[0], fast[1]);
        let (size, lasts) = (splasher.between(size[0], size[1]), splasher.between(lasts[0], lasts[1]));
        splasher.thrown.push(Spray { stuff, place: at, velocity, size, lasts, level: DRY, fine: 0.0 });
    };
    for _ in 0..if metal { 9 } else { 4 } {
        toss(Stuff::Sparks, [1.5, 5.0], [0.003, 0.004], [0.08, 0.30]);
    }
    for _ in 0..if metal { 1 } else { 4 } {
        toss(Stuff::Dust, [0.4, 1.6], [0.10, 0.22], [0.4, 1.0]);
    }
}

/// Whether an officer stands well enough to shoot at him, or can go on with that.
pub(super) fn aims(play: &Play, known: &Known, officer: &Officer, already: bool) -> bool {
    let far = officer.feet.distance(known.place);
    let [close, away] = if already { KEEPS } else { REACH };
    known.level >= FROM && known.seen && !known.gives_up() && (close..away).contains(&far) && play.is_clear(officer.feet, known.place)
}

/// Seconds until the next shot at that level.
pub(super) fn rests(level: usize) -> f32 {
    MEANS[level.clamp(FROM, 5) - FROM][0]
}

/// Where the muzzle of an officer is who aims.
pub(super) fn muzzle(play: &Play, officer: &Officer) -> Vec3 {
    let fist = play.streets.as_ref().and_then(|it| it.fist_of(officer.number));
    fist.map_or_else(|| officer.feet + way_of(officer.heading) * 0.55 + Vec3::Y * 1.42, |it| it.transform_point3(police::MUZZLE))
}

impl Police {
    /// One of them shoots at him from there.
    pub(super) fn shoots(&mut self, play: &mut Play, from: Vec3, known: &Known) {
        let [_, hits, hurts] = MEANS[known.level.clamp(FROM, 5) - FROM];
        let chest = known.place + Vec3::Y * if play.is_down() { 0.25 } else if known.drives { 0.85 } else { 1.15 };
        let far = from.distance(chest);
        let moves = (known.velocity.length() / 5.0).min(1.0);
        let chance = hits * (1.0 - 0.5 * ((far - 6.0) / 24.0).clamp(0.0, 1.0)) * (1.0 - (1.0 - RUNS) * moves) * if known.walled { SITS } else { 1.0 };
        let way = (chest - from).normalize_or(Vec3::Z);
        let to = if self.luck.chance(chance) {
            play.hurts(hurts * self.luck.between(0.8, 1.2));
            play.streets.iter_mut().for_each(|it| it.flinches(way.xz()));
            chest
        } else {
            // Past him, and into whatever stands there, or into the car around him.
            let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
            let aside = side * self.luck.between(0.35, 1.2) * if self.luck.chance(0.5) { 1.0 } else { -1.0 } + Vec3::Y * self.luck.between(-0.7, 0.6);
            let way = (chest + aside - from).normalize_or(way);
            let ends = play.wall_ahead(from, way, GOES);
            let car = known.walled.then_some(far - 0.7);
            let (stops, firm) = (car.or(ends).unwrap_or(GOES), car.or(ends).is_some());
            if firm {
                splinters(&mut play.splasher, from + way * (stops - 0.03), -way, known.walled);
            }
            from + way * stops
        };
        if let Some(hearing) = &mut play.hearing {
            hearing.shot(from, false);
        }
        if let Some(streets) = &mut play.streets {
            streets.hears_shots(&play.around, from, known.place);
        }
        play.scares_drivers(from, SHOTS);
        self.shots.push(Shot { from, to, since: 0.0, fire: 1.0 });
    }

    /// Lets the bullets fly on.
    pub(super) fn tend_shots(&mut self, seconds: f32) {
        self.shots.iter_mut().for_each(|it| it.since += seconds);
        self.shots.retain(|it| !it.is_over());
    }
}

impl Play {
    /// Draws what they hold in their hands, and what one sees of their bullets and of the fire that comes
    /// out of their pistols.
    pub(crate) fn show_shots(&self, mesh: &mut Mesh) {
        for (fist, baton) in self.streets.iter().flat_map(|it| it.armed()) {
            if baton { police::baton(mesh, fist) } else { police::pistol(mesh, fist) }
        }
        let eye = self.view().eye;
        self.police.shots.iter().for_each(|it| it.show(mesh, eye));
    }

    /// The light that this throws around it.
    pub(crate) fn shot_lights(&self) -> impl Iterator<Item = Lamp> {
        self.police.shots.iter().filter_map(Shot::light)
    }
}

/// A strip of light from one place to another one, which gets narrower at both ends and faces the eye.
fn ribbon(mesh: &mut Mesh, [from, to]: [Vec3; 2], eye: Vec3, wide: f32, paint: Paint) {
    let along = to - from;
    let middle = from.lerp(to, 0.35);
    let out = (eye - middle).normalize_or(Vec3::Y);
    let across = along.cross(out).normalize_or(Vec3::X) * wide;
    let mut kit = Kit::in_the_world(mesh);
    kit.face([from, middle + across, to, middle - across], out, 1.0, paint);
    // From behind as well.
    kit.face([from, middle - across, to, middle + across], -out, 1.0, paint);
}
