//! The fire dance at the temple on the cliff: the men who sing and are its only music, the four who dance the story of Rama,
//! Sita, their enemy Ravana and the white monkey Hanoman, and everybody in the seats. An hour of the game is two minutes of
//! ours, and that is how long it takes.
//!
//! Where somebody is and what they do follows from the seconds since six o'clock alone. So whoever comes late finds
//! everything as far on as it should be, and it fits the chant, which cannot wait. The ring of fire is in kecak/fire.rs, and
//! what a ticket is good for in kecak.rs of the crate.

mod clips;
mod dancers;
mod fire;
mod guests;
mod poses;
mod singers;
pub(crate) mod ways;

use glam::{Vec2, Vec3, Vec3Swizzles, Vec4Swizzles, vec3};
use studio_assets::crowd::{Look, Passers};
use studio_core::Lamp;
use studio_core::cliff_temple::{ARENA, TIER, TIERS, TOP_WALK};

use super::bones::HEAD;
use super::gait::Gait;
use super::rise::Held;
use super::streets::Player;
use super::{Figure, Gesture, Luck, Manner, Steering, Streets, dress, frame};
use crate::fire::Flame;
use dancers::Dancer;
pub use fire::Spark;
use fire::{Fire, KICKS, kicked};
use guests::Guest;
use singers::Singer;

/// The show takes so many seconds. The singers are there so long before it, and gone so long after it.
pub(crate) const LONG: f32 = 120.0;
const EARLY: f32 = 22.0;
const LATE: f32 = 44.0;
/// Everybody is there while the player is closer to the stage than the first of these, in metres, until he is further away
/// than the second one.
const COMES: f32 = 135.0;
const GOES: f32 = 170.0;
/// Closer than this one cannot walk through somebody.
const TOUCH: f32 = 0.46;

/// How much of something there is that goes on from one time to another one, and begins and ends within so many seconds.
fn during(time: f32, [from, until]: [f32; 2], fade: f32) -> f32 {
    let share = ((time - from) / fade).min((until - time) / fade).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// Somebody at the stage, whose feet know where they stand for as long as they stand on them.
struct Body {
    figure: Figure,
    stands: bool,
}

impl Body {
    fn new(streets: &Streets, (index, look): (usize, &Look), at: Steering, luck: &mut Luck) -> Self {
        let clothes = dress(look, luck);
        let manner = Manner { arms: luck.between(0.7, 1.1), seed: luck.share(), ..Manner::default() };
        let mut at = at;
        at.place += ways::middle();
        let level = ways::ground(at.place - ways::middle());
        Self { figure: Figure::new((index, look), streets.bones[index].clone(), clothes, manner, &at, |_| level), stands: false }
    }

    /// Stands or walks there on their own feet, and tells how, and how high the ground is.
    fn on_feet(&mut self, own: &Steering, seconds: f32) -> (Held, f32) {
        let middle = ways::middle();
        let steering = Steering { place: own.place + middle, ..*own };
        let ground = |at: Vec2| ways::ground(at - middle);
        let it = &mut self.figure;
        if !self.stands || it.now.w_axis.xz().distance(steering.place) > 1.0 {
            it.gait = Gait::new(&it.bones, it.gait.manner, &steering, ground);
            self.stands = true;
        }
        it.gait.update(&it.bones, &steering, &Gesture::default(), ground, seconds, &mut it.placed);
        it.sway.floor = it.sway.floor.map(|_| it.gait.level());
        (Held::of(&it.bones, &it.placed, it.gait.level()), it.gait.level())
    }

    /// Holds themselves like that at a place, with the ground at a height.
    fn hold(&mut self, held: &Held, own: &Steering, level: f32, seconds: f32) {
        let steering = Steering { place: own.place + ways::middle(), ..*own };
        let it = &mut self.figure;
        if it.now.w_axis.xz().distance(steering.place) > 1.0 {
            it.now = frame(&steering);
        }
        it.sway.floor = it.sway.floor.map(|_| level);
        let bones = it.bones.clone();
        let posture = held.posture(&bones, level, &mut it.placed);
        it.hold(posture, &steering, level, false, seconds);
    }

    /// Where they are, in the world.
    fn at(&self) -> Vec3 {
        let it = &self.figure;
        vec3(it.now.w_axis.x, it.level, it.now.w_axis.z)
    }

    fn head(&self) -> Option<Vec3> {
        self.figure.placed.get(HEAD).map(|it| (self.figure.now * it.place.with_y(it.place.y - self.figure.level).extend(1.0)).truncate() + Vec3::Y * self.figure.level)
    }
}

pub struct FireDance {
    singers: Vec<Singer>,
    dancers: Vec<Dancer>,
    guests: Vec<Guest>,
    fire: Fire,
    /// How many seconds are over since six o'clock, unless it is always the same time of the day.
    clock: Option<f32>,
}

impl FireDance {
    fn new(streets: &Streets) -> Self {
        let mut luck = Luck::new(0xf12e_da7ce);
        Self {
            singers: singers::all(streets, &mut luck),
            dancers: dancers::all(streets, &mut luck),
            guests: guests::all(streets, &mut luck),
            fire: Fire::new(),
            clock: None,
        }
    }

    /// The seconds since it began, while any of the dancers and singers are there.
    pub(crate) fn time(&self) -> Option<f32> {
        self.clock.filter(|it| (-EARLY..LONG + LATE).contains(it))
    }

    fn update(&mut self, clock: Option<f32>, seconds: f32) {
        self.clock = clock;
        if let Some(time) = self.time() {
            self.singers.iter_mut().for_each(|it| it.go_on(time, seconds));
            self.dancers.iter_mut().for_each(|it| it.go_on(time, seconds));
        }
        let looks = self.star();
        // In a part of the story that keeps its hour nobody comes and nobody goes.
        self.guests.iter_mut().for_each(|it| it.go_on(clock.unwrap_or(guests::STILL), looks, seconds));
    }

    /// What all eyes are on: the monkey, once he is there, and before that whoever dances.
    pub(crate) fn star(&self) -> Vec3 {
        let star = self.dancers.iter().rev().filter(|it| self.time().is_some_and(|time| it.is_there(time) && time > 38.0)).find_map(|it| it.body.head());
        star.unwrap_or(ways::middle().extend(ARENA + 1.2).xzy())
    }

    /// Between the eyes of one of those who dance, by the name of their part, while they are there.
    pub(crate) fn face_of(&self, name: &str) -> Option<Vec3> {
        let time = self.time()?;
        let it = self.dancers.iter().find(|it| it.name == name && it.is_there(time))?;
        Some(it.body.head()? + 0.09 * Vec3::Y)
    }

    /// Everybody who is there right now.
    fn bodies(&self) -> impl Iterator<Item = &Body> {
        let (time, clock) = (self.time(), self.clock.unwrap_or(guests::STILL));
        let singers = self.singers.iter().filter(move |_| time.is_some()).map(|it| &it.body);
        let dancers = self.dancers.iter().filter(move |it| time.is_some_and(|time| it.is_there(time))).map(|it| &it.body);
        singers.chain(dancers).chain(self.guests.iter().filter(move |it| it.is_there(clock)).map(|it| &it.body))
    }

    pub fn show(&self, passers: &mut Passers) {
        self.bodies().for_each(|it| it.figure.show(passers));
    }

    /// Takes from the way that somebody goes what would lead them into one of them.
    pub fn bump(&self, feet: Vec3, wish: &mut Vec2, velocity: &mut Vec3) {
        for it in self.bodies() {
            let away = feet - it.at();
            let far = away.xz().length();
            if far > TOUCH || !(-1.3..1.7).contains(&away.y) {
                continue;
            }
            let way = away.xz() / far.max(1e-3);
            *wish += way * (-wish.dot(way)).max(0.0);
            let toward = -velocity.xz().dot(way);
            if toward > 0.0 {
                velocity.x += way.x * toward;
                velocity.z += way.y * toward;
            }
        }
    }

    pub(crate) fn flames(&self) -> impl Iterator<Item = Flame> {
        self.time().into_iter().flat_map(|time| self.fire.flames(time))
    }

    pub(crate) fn sparks(&self) -> impl Iterator<Item = Spark> {
        self.time().into_iter().flat_map(|time| self.fire.sparks(time))
    }

    pub(crate) fn husks(&self, kit: &mut studio_town::mesh::Kit<'_>) {
        if let Some(time) = self.time() {
            self.fire.show(time, kit);
        }
    }

    /// Two floodlights behind the last row of seats, and what the stage throws back at those who watch. The floodlights are
    /// far away and there are two of them, so each is weaker than a street lamp: it is evening, and nobody dances in the light
    /// of a stadium. While the fire burns on the stage there is little other light, and the faces in the seats get red.
    pub(crate) fn lamps(&self) -> impl Iterator<Item = Lamp> {
        const FLOODS: f32 = 9.0;
        let clock = self.clock.unwrap_or(guests::STILL);
        let bright = during(clock, [-50.0, LONG + 110.0], 3.0);
        let fire = during(clock, [76.0, 107.0], 3.0);
        let floods = [-0.86, 0.86].map(|turn| {
            let at = ways::middle() + ways::spot(TOP_WALK - 0.75, turn);
            let place = vec3(at.x, ARENA + TIER * TIERS as f32 + 4.6, at.y);
            let middle = ways::middle() - ways::spot(2.0, 0.0);
            let way = (vec3(middle.x, ARENA, middle.y) - place).normalize();
            let colour = vec3(1.0, 0.80, 0.56) * FLOODS * bright * (1.0 - 0.72 * fire);
            Lamp { cone: Some((way, 0.52)), starts: Lamp::ALWAYS, ..Lamp::new(place, colour, 64.0) }
        });
        // It comes from a little to one side, or their faces would look flat, and it flickers as the fire does.
        let at = ways::middle() + ways::spot(7.5, 0.6);
        let flickers = 1.0 + 0.14 * fire * (clock * 11.3).sin() * (clock * 3.7).sin();
        let colour = vec3(1.0, 0.72, 0.44).lerp(vec3(1.3, 0.56, 0.19), fire) * 3.4 * bright * flickers;
        let seats = Lamp {
            cone: Some((Vec3::X, 1.45)),
            starts: Lamp::ALWAYS,
            haze: 0.0,
            ..Lamp::new(vec3(at.x, ARENA + 3.6, at.y), colour, 32.0)
        };
        floods.into_iter().chain([seats]).filter(move |_| bright > 0.01)
    }

    /// When the last kick was before that time, unless there was none in so many seconds.
    pub(crate) fn kicked(&self, within: f32) -> Option<(usize, Vec3)> {
        let time = self.time()?;
        let last = (0..KICKS).rev().find(|it| (0.0..within).contains(&(time - kicked(*it))))?;
        Some((last, fire::contact(last)))
    }
}

impl Streets {
    /// Those who are at the stage of the temple, for as long as somebody is close enough to see it. `clock` counts the seconds
    /// since the dance began, as long as it gets later at all.
    pub(crate) fn perform(&mut self, player: &Player, clock: Option<f32>, seconds: f32) {
        let away = player.feet.xz().distance(ways::middle());
        if away > GOES || self.stay_away {
            self.dance = None;
        } else if self.dance.is_none() && away < COMES && !self.street.is_empty() {
            self.dance = Some(FireDance::new(self));
        }
        if let Some(dance) = &mut self.dance {
            dance.update(clock, seconds);
        }
    }

    /// Those who look like somebody of the story that is danced, or of its singers.
    fn cast(&self, name: &str) -> Vec<usize> {
        let is = |it: &Look| it.cast.as_deref().is_some_and(|it| it.trim_end_matches(char::is_numeric) == name);
        (0..self.looks.len()).filter(|it| is(&self.looks[*it])).collect()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::crowd::Bones;
    use glam::vec2;

    /// Those of the library, once it has been prepared.
    pub fn streets() -> Option<Streets> {
        let file = studio_assets::library_folder().join(studio_assets::crowd::FILE);
        let looks = studio_assets::crowd::wardrobe(&file).ok()?.looks(1);
        looks.iter().any(|it| it.cast.as_deref() == Some("hanoman")).then(|| Streets::new(looks, 5))
    }

    /// The names and the bones of all who have a part in it.
    pub fn everybody() -> Option<Vec<(String, std::sync::Arc<Bones>)>> {
        let streets = streets()?;
        let parts = ["hanoman", "ravana", "rama", "sita", "singer"].into_iter().flat_map(|it| streets.cast(it));
        Some(parts.map(|it| (streets.looks[it].cast.clone().unwrap_or_default(), streets.bones[it].clone())).collect())
    }

    /// Nobody jumps, flies or stands in the fire, the singers do not run into each other, and everybody is on time.
    #[test]
    fn the_whole_evening_goes_as_it_should() {
        let Some(streets) = streets() else { return };
        let mut dance = FireDance::new(&streets);
        let step = 1.0 / 30.0;
        let mut before: Vec<Vec3> = Vec::new();
        let mut closest = [(f32::MAX, 0.0, [0, 0]); 2];
        for tick in 0..((LONG + EARLY + LATE) / step) as i32 {
            let time = tick as f32 * step - EARLY;
            dance.update(Some(time), step);
            let now: Vec<Vec3> = dance.singers.iter().map(|it| it.body.at()).chain(dance.dancers.iter().map(|it| it.body.at())).collect();
            for (index, (a, b)) in before.iter().zip(&now).enumerate() {
                let there = index < dance.singers.len() || dance.dancers[index - dance.singers.len()].is_there(time - step);
                assert!(!there || a.distance(*b) < 0.34, "{index} goes from {a} to {b} at {time}");
            }
            let men = &now[..dance.singers.len()];
            for (index, a) in men.iter().enumerate() {
                for (other, b) in men.iter().enumerate().skip(index + 1) {
                    let far = a.distance(*b);
                    let walk = &mut closest[usize::from(!(21.0..65.0).contains(&time) && !(80.0..107.0).contains(&time))];
                    if far < walk.0 {
                        *walk = (far, time, [index, other]);
                    }
                }
            }
            before = now;
        }
        println!("closest while they sit and while they walk: {closest:?}");
        assert!(closest[0].0 > 0.7, "two of them sit too close to each other: {:?}", closest[0]);
        assert!(closest[1].0 > 0.3, "two of them come too close: {:?}", closest[1]);
    }

    /// The cloth of the singers lies on their thighs and on the ground, and is never torn apart between two of its ribs.
    #[test]
    fn a_cloth_lies_on_whoever_sits() {
        use crate::crowd::bones::{RIBS, SHIN, THIGH};
        let Some(streets) = streets() else { return };
        let mut dance = FireDance::new(&streets);
        for (second, sit) in [(31.0, true), (85.0, true), (115.0, false)] {
            (0..40).for_each(|tick| dance.update(Some(second + tick as f32 / 40.0), 1.0 / 40.0));
            for (index, it) in dance.singers.iter().enumerate() {
                let (joints, level) = (&it.body.figure.placed, it.body.figure.level);
                let bends = &joints[RIBS + 16..RIBS + 32];
                let knee = joints[THIGH[0] + SHIN].place.y - level;
                assert_eq!(knee < 0.3, sit, "singer {index} has his knee at {knee} at {second}");
                for (rib, bend) in bends.iter().enumerate() {
                    let (high, beside) = (bend.place.y - level, bend.turn.angle_between(bends[(rib + 1) % 16].turn));
                    assert!(beside < 2.3, "rib {rib} of singer {index} points {beside} away from the next one at {second}");
                    let least = if !sit { 0.7 } else if [3, 13].contains(&rib) { 0.16 } else { 0.0 };
                    assert!(high > least && (!sit || high < 0.36), "rib {rib} of singer {index} is {high} above the ground at {second}");
                }
            }
        }
    }

    #[test]
    fn those_who_are_not_there_are_in_nobodys_way() {
        let Some(streets) = streets() else { return };
        let mut dance = FireDance::new(&streets);
        dance.update(None, 0.1);
        let middle = ways::middle();
        let (mut wish, mut velocity) = (vec2(1.0, 0.0), Vec3::X);
        dance.bump(vec3(middle.x, ARENA, middle.y), &mut wish, &mut velocity);
        assert_eq!(wish, vec2(1.0, 0.0));
        assert!(dance.time().is_none() && dance.flames().next().is_none());
    }
}
