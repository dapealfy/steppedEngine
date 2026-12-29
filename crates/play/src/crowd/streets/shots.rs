//! What the player's bullets do to people in the streets and to whoever sits in a car, and what they make of him with
//! a weapon in his hands. Whoever is hit falls. A bullet in the head is the end of anybody, at once and from however
//! far away, and so are two of a pistol and one shot of a shotgun wherever they go, with a vest and without one.
//! Whoever still can gets up again and runs. Whoever has a weapon pointed at them raises their hands, until they dare to
//! run.

use glam::Vec3Swizzles;

use super::watch::{Incident, sees};
use super::*;
use crate::STEP;
use crate::crowd::bones::{ARM, FOOT, FOREARM, HAND, HEAD, HIPS, NECK, SHIN, SHOULDER, SPINE2, THIGH, TOES};

/// So much harm nobody survives, as the numbers of the weapons count: [`crate::arms::Facts::damage`]. Officers
/// wear something below their shirts and take so much more.
const LIVES: f32 = 6.0;
const VEST: f32 = 1.7;
/// How fast a bullet takes somebody along, in metres a second: any one, and so much more for each point of harm. Of
/// that no more than such a share is left for whoever is dead at once: they fall where they stand.
const PUSHES: (f32, f32) = (1.1, 0.22);
const FALLS_THERE: f32 = 0.55;
/// From so close people mind that he aims at them, in metres. For so many seconds they stand there with their hands
/// up, and for so many after that they run.
const MINDS: f32 = 16.0;
const DARES: [f32; 2] = [1.4, 4.0];
const RUNS: [f32; 2] = [6.0, 11.0];
/// How bad it is for the police that he aims at somebody, shoots at all, and throws a grenade.
const THREATENS: f32 = 1.0;
const FIRES: f32 = 1.5;
const BLASTS: f32 = 5.0;
/// Whom he does it to if that is nobody: he shoots around, or something explodes. No person has these numbers.
const NOBODY: [u32; 2] = [u32::MAX, u32::MAX - 1];
/// Nobody has a number either as long as they sit in a car. For the police they count from here on, by that of the car.
const SEATED: u32 = 0x7000_0000;

/// What the bullets of one shot do to somebody.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Wound {
    /// How much harm all of them do together, and whether one of them is in the head.
    pub harm: f32,
    pub head: bool,
    /// So many shots like this one are the end of anybody.
    pub kills: u32,
}

/// Where a bullet hits somebody.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Limb {
    Head,
    Trunk,
    Arm,
    Leg,
}

impl Limb {
    /// How much worse that is than in the chest. In the head it is the end of them in any case.
    pub(crate) fn counts(self) -> f32 {
        match self {
            Self::Head => 3.0,
            Self::Trunk => 1.0,
            Self::Arm => 0.4,
            Self::Leg => 0.5,
        }
    }
}

/// People as a bullet meets them: rods from one bone to another one, how thick they are, in metres, and which limb
/// that is.
const RODS: [(usize, usize, f32, Limb); 14] = [
    (NECK, HEAD, 0.075, Limb::Head),
    (HIPS, SPINE2, 0.155, Limb::Trunk),
    (SPINE2, NECK, 0.120, Limb::Trunk),
    (SHOULDER[0] + ARM, SHOULDER[1] + ARM, 0.095, Limb::Trunk),
    (THIGH[0], THIGH[0] + SHIN, 0.085, Limb::Leg),
    (THIGH[1], THIGH[1] + SHIN, 0.085, Limb::Leg),
    (THIGH[0] + SHIN, THIGH[0] + FOOT, 0.062, Limb::Leg),
    (THIGH[1] + SHIN, THIGH[1] + FOOT, 0.062, Limb::Leg),
    (THIGH[0] + FOOT, THIGH[0] + TOES, 0.050, Limb::Leg),
    (THIGH[1] + FOOT, THIGH[1] + TOES, 0.050, Limb::Leg),
    (SHOULDER[0] + ARM, SHOULDER[0] + FOREARM, 0.055, Limb::Arm),
    (SHOULDER[1] + ARM, SHOULDER[1] + FOREARM, 0.055, Limb::Arm),
    (SHOULDER[0] + FOREARM, SHOULDER[0] + HAND, 0.048, Limb::Arm),
    (SHOULDER[1] + FOREARM, SHOULDER[1] + HAND, 0.048, Limb::Arm),
];
/// The skull, from the bone of the head upwards, and how thick it is.
const SKULL: (f32, f32, f32) = (0.045, 0.125, 0.108);

/// How far a bullet flies from there until it comes into a rod that is so thick, if it does.
pub(crate) fn meets(from: Vec3, way: Vec3, [a, b]: [Vec3; 2], thick: f32) -> Option<f32> {
    let (rod, to) = (b - a, a - from);
    let (long, along) = (rod.length_squared(), rod.dot(way));
    let across = long - along * along;
    // Where on the rod the two lines come closest to each other.
    let share = match across > 1e-7 {
        true => ((to.dot(way) * along - to.dot(rod)) / across).clamp(0.0, 1.0),
        // It flies along the rod, and meets the closer end of it.
        false => f32::from(along < 0.0),
    };
    let closest = a + rod * share;
    let far = (closest - from).dot(way);
    let apart = (from + way * far).distance_squared(closest);
    (far > 0.0 && apart < thick * thick).then(|| (far - (thick * thick - apart).sqrt()).max(0.0))
}

/// For trying what weapons do.
#[cfg(test)]
impl Streets {
    /// Where the middle of the skull is of all who are in the streets, or of all who sit at a wheel, by their numbers
    /// or by those of their cars.
    pub(crate) fn skulls(&self, seated: bool) -> Vec<(u32, Vec3)> {
        let skull = |it: &Figure| it.head().transform_point3(vec3(0.0, 0.5 * (SKULL.0 + SKULL.1), 0.015));
        if seated {
            return self.drivers.iter().map(|it| (it.key, skull(&it.figure))).collect();
        }
        self.people.iter().map(|it| (it.number, skull(&it.figure))).collect()
    }

    /// Somebody stands there, and looks that way. Tells their number.
    pub(crate) fn stands(&mut self, around: &Surroundings, place: Vec2, heading: f32) -> Option<u32> {
        let plan = Plan::Stand { facing: heading, left: f32::MAX };
        self.add(around, Spot { place, level: around.land.ground(place), heading, plan }, false);
        self.people.last().map(|it| it.number)
    }

    /// The number of an officer who stands on the street.
    pub(crate) fn on_patrol(&self) -> Option<u32> {
        self.people.iter().find(|it| it.contact.officer && it.down.is_none()).map(|it| it.number)
    }

    pub(crate) fn is_over(&self, number: u32) -> bool {
        self.people.iter().any(|it| it.number == number && it.is_down_for_good())
    }
}

/// How far a bullet flies until it goes into somebody who is held like that, and where that is.
pub(in crate::crowd) fn goes_into(figure: &Figure, from: Vec3, way: Vec3) -> Option<(f32, Limb)> {
    let bones = figure.in_the_world();
    let (chest, head) = (bones.get(SPINE2)?, bones.get(HEAD)?);
    let along = (chest.place - from).dot(way);
    if along < -1.0 || (from + way * along).distance(chest.place) > 1.5 {
        return None;
    }
    let skull = [SKULL.0, SKULL.1].map(|up| head.place + head.turn * vec3(0.0, up, 0.015));
    let rods = RODS.iter().map(|&(a, b, thick, limb)| ([bones[a].place, bones[b].place], thick, limb));
    let all = rods.chain([(skull, SKULL.2, Limb::Head)]);
    all.filter_map(|(rod, thick, limb)| meets(from, way, rod, thick).map(|far| (far, limb))).min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The wounds that somebody has after one more shot, who had so many before.
fn wounded(before: f32, wound: Wound, officer: bool) -> f32 {
    // A vest does not go up to the head, and does not help for long either.
    let harm = (wound.harm / if officer { VEST } else { 1.0 }).max(LIVES / wound.kills as f32);
    if wound.head { LIVES } else { before + harm }
}

impl Streets {
    /// Whom a bullet hits first on its way from there, how far away that is, and which limb.
    pub(crate) fn in_the_way(&self, from: Vec3, way: Vec3, most: f32) -> Option<(f32, u32, Limb)> {
        let hits = self.people.iter().filter_map(|it| goes_into(&it.figure, from, way).map(|(far, limb)| (far, it.number, limb)));
        hits.filter(|it| it.0 < most).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The same for those who sit at the wheel of a car or on a scooter, by its number.
    pub(crate) fn seated_in_the_way(&self, from: Vec3, way: Vec3, most: f32) -> Option<(f32, u32, Limb)> {
        let hits = self.drivers.iter().filter_map(|it| goes_into(&it.figure, from, way).map(|(far, limb)| (far, it.key, limb)));
        hits.filter(|it| it.0 < most).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// One shot of his hits somebody there, that way. Returns whether that was the end of them.
    pub(crate) fn is_shot(&mut self, around: &mut Surroundings, number: u32, (at, way): (Vec3, Vec3), wound: Wound, player: &Player) -> bool {
        let Some(it) = self.people.iter_mut().find(|it| it.number == number) else { return false };
        let (feet, was) = (it.at(), it.is_down_for_good());
        it.wounds = wounded(it.wounds, wound, it.contact.officer);
        let ends = it.wounds >= LIVES;
        // Once they are up again nothing keeps them there.
        let seconds = it.luck.between(10.0, 16.0);
        it.run_from(&around.land, player.feet.xz(), seconds);
        let fast = PUSHES.0 + PUSHES.1 * wound.harm;
        // Whoever is dead falls where they stand.
        let flies = way * fast * if ends && !was { FALLS_THERE } else { 1.0 } + Vec3::Y * 0.12 * fast * f32::from(!ends);
        // Above their hips it throws them over, and below it takes the feet from under them.
        let spin = (at - feet - Vec3::Y * 0.95).cross(way) * 1.3 * fast;
        it.is_flung(around, flies, spin.clamp_length_max(4.0), 0.0);
        if ends {
            it.dies();
        } else {
            it.mind.say(if it.luck.chance(0.6) { Cue::Ouch } else { Cue::Help });
        }
        self.hits += 1;
        self.hit = Some(number);
        if !was {
            self.record(around, Incident::Shooting, number, feet, player);
            self.mind_hit(number, feet.xz(), 8.0, true);
        }
        ends && !was
    }

    /// The same for whoever sits at the wheel of the car with that number, or on that scooter. Returns whether that was
    /// the end of them, if there is anybody.
    pub(crate) fn is_shot_at_the_wheel(&mut self, around: &Surroundings, key: u32, wound: Wound, player: &Player) -> Option<bool> {
        let officer = self.is_police(key);
        let it = self.drivers.iter_mut().find(|it| it.key == key)?;
        let was = it.is_dead();
        let wounds = wounded(it.wounds, wound, officer);
        it.is_hit(wounds, wounds >= LIVES);
        let (dead, place) = (it.is_dead(), it.place());
        if dead && !was {
            self.slain.push(key);
        }
        if !was {
            self.hits += 1;
            self.record(around, Incident::Shooting, SEATED + key, place, player);
            self.mind_hit(SEATED + key, place.xz(), 8.0, true);
        }
        Some(dead)
    }

    /// Whether whoever that number of the police means sits in a car of theirs.
    pub(super) fn is_seated_officer(&self, number: u32) -> bool {
        number.checked_sub(SEATED).is_some_and(|key| self.is_police(key))
    }

    /// He shoots there, whether he hits anybody or not: whoever sees it calls the police.
    pub(crate) fn sees_him_fire(&mut self, around: &Surroundings, player: &Player) {
        self.record_as(around, Incident::Shooting, NOBODY[0], player.feet, player, FIRES);
    }

    /// Something that he has thrown explodes there.
    pub(crate) fn sees_a_blast(&mut self, around: &Surroundings, at: Vec3, player: &Player) {
        self.record_as(around, Incident::Blast, NOBODY[1], at, player, BLASTS);
    }

    /// A grenade lies there: whoever is that close runs from it, and nobody else has seen it.
    pub(crate) fn sees_a_grenade(&mut self, around: &Surroundings, at: Vec3, close: f32) {
        for it in self.people.iter_mut().filter(|it| it.down.is_none() && !it.contact.officer) {
            if it.at().distance(at) < close && sees(around, it, at, close) {
                it.startled = (at, 1.5);
                let seconds = it.luck.between(4.0, 7.0);
                it.run_from(&around.land, at.xz(), seconds);
                if it.luck.chance(0.5) {
                    it.mind.say(Cue::OhGod);
                }
            }
        }
    }

    /// He aims at somebody.
    pub(crate) fn is_aimed_at(&mut self, around: &Surroundings, number: u32, player: &Player) {
        let Some(it) = self.people.iter_mut().find(|it| it.number == number) else { return };
        let busy = it.down.is_some() || it.contact.officer || it.contact.hostile() || it.flees > 0.5;
        if busy || !sees(around, it, player.feet, MINDS) {
            return;
        }
        it.startled = (player.feet + Vec3::Y * 1.3, 1.0);
        let begins = it.aimed_at <= 0.0;
        if begins {
            it.aimed_at = it.luck.between(DARES[0], DARES[1]) * (1.3 - it.mind.nature.nerve);
            it.mind.say(if it.luck.chance(0.5) { Cue::OhGod } else { Cue::LeaveMe });
        }
        it.aimed_at -= STEP;
        it.braces = it.braces.max(0.35);
        if it.aimed_at <= 0.0 {
            it.braces = 0.0;
            let seconds = it.luck.between(RUNS[0], RUNS[1]);
            it.run_from(&around.land, player.feet.xz(), seconds);
        }
        if begins {
            let at = it.at();
            self.record_as(around, Incident::Shooting, number, at, player, THREATENS);
        }
    }
}

impl Passerby {
    /// That was the end of them. No muscle holds them any more: they go down like a sack, without a word.
    pub(in crate::crowd) fn dies(&mut self) {
        self.gone = true;
        self.speech = None;
        (self.figure.mien.lids, self.figure.mien.gape, self.figure.mien.voice) = (0.92, 0.3, 0.0);
        if let Some(Down::Falls(ragdoll)) = &mut self.down {
            ragdoll.slacken();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bullet_goes_into_a_rod_or_past_it() {
        let rod = [vec3(0.0, 1.0, 10.0), vec3(0.0, 1.6, 10.0)];
        let far = |from: Vec3, way: Vec3| meets(from, way.normalize(), rod, 0.1);
        assert!((far(Vec3::Y * 1.3, Vec3::Z).unwrap() - 9.9).abs() < 1e-3);
        assert!(far(vec3(0.05, 1.3, 0.0), Vec3::Z).is_some_and(|it| (9.9..10.0).contains(&it)), "it grazes them");
        assert_eq!(far(vec3(0.12, 1.3, 0.0), Vec3::Z), None);
        assert_eq!(far(Vec3::Y * 1.3, Vec3::NEG_Z), None, "they stand behind him");
        // Over its end, and right at it from above.
        assert_eq!(far(Vec3::Y * 1.75, Vec3::Z), None);
        assert!((far(vec3(0.0, 5.0, 10.0), Vec3::NEG_Y).unwrap() - 3.3).abs() < 1e-3);
    }

    #[test]
    fn one_in_the_head_is_the_end_of_anybody() {
        for officer in [false, true] {
            assert!(wounded(0.0, Wound { harm: 0.1, head: true, kills: 2 }, officer) >= LIVES, "from however far away");
            assert!(wounded(0.0, Wound { harm: 0.1, head: false, kills: 2 }, officer) < LIVES);
        }
    }

    #[test]
    fn two_of_a_pistol_and_one_of_a_shotgun_are_enough_anywhere_else() {
        use crate::arms::{Arm, Class};
        for facts in Arm::ALL.map(Arm::facts).into_iter().filter(|it| it.class != Class::Grenade) {
            for (limb, officer) in [Limb::Trunk, Limb::Arm, Limb::Leg].into_iter().flat_map(|limb| [(limb, false), (limb, true)]) {
                // One of its balls, far away and behind the engine of a car.
                let worst = Wound { harm: 0.1 * facts.damage * limb.counts() / facts.balls as f32, head: false, kills: facts.kills };
                let mut wounds = 0.0;
                let shots = (1..9).find(|_| {
                    wounds = wounded(wounds, worst, officer);
                    wounds >= LIVES
                });
                assert_eq!(shots, Some(if facts.class == Class::Pistol { 2 } else { 1 }), "{} in the {limb:?}, officer: {officer}", facts.name);
            }
        }
        // A heavy one in the chest is still worse.
        let heavy = Wound { harm: Arm::Badak.facts().damage, head: false, kills: 2 };
        assert!(wounded(0.0, heavy, false) >= LIVES && wounded(0.0, heavy, true) < LIVES);
    }
}
