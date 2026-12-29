//! Where he can hide from the police: in bushes, and behind a house or a wall that stands between him and the
//! street. Nobody finds him there who has not seen him go in, as long as he does not run and nobody walks
//! right into him: they look for him where they saw him last, and not where he is.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles};
use studio_town::Settled;

use super::Police;
use crate::Play;
use crate::crowd::clear_between;
use crate::traffic::is_open;

/// Bushes are asked for as long as the police look for him on foot, this far around him, and again once he is so
/// far from there.
pub const BUSHES_REACH: f32 = 42.0;
const AGAIN: f32 = 20.0;
/// Lower ones hide nobody at all, and all those around somebody have to be so high together. Whoever is so far
/// beyond the edge of one is still in it.
const LEAFY: f32 = 0.5;
const HIDES: f32 = 0.9;
const BESIDE: f32 = 0.45;

/// He has to be so far from where they saw him last, in metres, and may be so fast there, in metres a second.
const AWAY: f32 = 6.0;
const QUIET: f32 = 2.6;
/// A wall hides him that is so close to him, and a roof that is no higher than that above him. A post or the
/// trunk of a palm is not wide enough: it is only in one of twelve directions.
const WALL: f32 = 3.5;
const ROOF: f32 = 9.0;
const WIDE: usize = 2;
/// He must not be seen from the streets that are so close to him, neither from right beside him nor from so far
/// to each side of that. A single gap between two houses does not give him away.
const STREET: f32 = 60.0;
const ALONG: f32 = 14.0;
const GAPS: usize = 1;
/// Whoever has seen him go into bushes sees him in there from so close.
pub(super) const LEAVES: f32 = 7.0;
/// Whoever is so close to him walks right into him, wherever he hides.
pub(super) const BUMPS: f32 = 1.0;
/// While they look around for him they do not come closer than that to where he hides.
pub(super) const SHUNS: f32 = 9.0;
/// So high above the ground are his chest and the eyes of whoever looks for him.
const CHEST: f32 = 1.2;
const EYES: f32 = 1.6;

/// Leaves from the ground on, so far to each side and so high. One walks through them, and can hide there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bush {
    pub foot: Vec3,
    pub wide: f32,
    pub tall: f32,
}

/// All of them around a place, once somebody has looked for them there.
#[derive(Default)]
pub(super) struct Bushes {
    place: Option<Vec2>,
    all: Vec<Bush>,
}

impl Bushes {
    pub fn are_known(&self, at: Vec2) -> bool {
        self.place.is_some_and(|it| it.distance(at) < AGAIN)
    }

    /// What stands in gardens and parks.
    pub fn planted(settled: &Settled, place: Vec2) -> Self {
        let plants = settled.green.iter().chain(settled.facts.iter().flat_map(|it| &it.plants));
        let near = plants.filter(|it| it.place.xz().distance(place) < BUSHES_REACH);
        let bushes = near.filter_map(|it| {
            // How far they reach to each side, and how high they get.
            let [wide, tall] = match it.asset {
                "shrub" => [0.75, 1.0],
                "taro" => [0.8, 1.2],
                "fern" => [0.7, 0.7],
                "sapling" => [0.6, 1.8],
                "banana" => [1.2, 2.8],
                _ => return None,
            };
            Some(Bush { foot: it.place, wide: wide * it.scale, tall: tall * it.scale })
        });
        Self { place: Some(place), all: bushes.collect() }
    }

    /// How high the leaves are around somebody who stands there, all of them together.
    fn around(&self, feet: Vec3) -> f32 {
        let within = |it: &&Bush| {
            let by = feet - it.foot;
            it.tall > LEAFY && by.xz().length() < it.wide + BESIDE && by.y.abs() < 1.5
        };
        self.all.iter().filter(within).map(|it| it.tall).sum()
    }
}

/// How close the straight way from one place to another comes to a third one.
pub(super) fn comes_by(from: Vec2, to: Vec2, at: Vec2) -> f32 {
    let way = to - from;
    let share = ((at - from).dot(way) / way.length_squared().max(1e-3)).clamp(0.0, 1.0);
    at.distance(from + way * share)
}

impl Police {
    /// Whether he is in bushes.
    pub(super) fn is_in_leaves(&self, feet: Vec3) -> bool {
        self.wild.around(feet) + self.planted.around(feet) >= HIDES
    }

    /// For finding faults: how many bushes there are around him, and how high the leaves are where he stands.
    pub(super) fn tell_of_bushes(&self, feet: Vec3) -> String {
        let [wild, planted] = [&self.wild, &self.planted];
        let high = wild.around(feet) + planted.around(feet);
        format!("{} wild bushes and {} planted ones, {high:.1} m of leaves around him, hides {}", wild.all.len(), planted.all.len(), self.hides)
    }
}

impl Play {
    /// Where the bushes should be asked for that grow wild, if they should.
    pub fn bushes_wanted(&self) -> Option<Vec2> {
        let feet = self.player().feet.xz();
        (self.police.is_after_him() && self.driving.is_none() && !self.police.wild.are_known(feet)).then_some(feet)
    }

    /// The bushes that grow wild around a place, for hiding in them.
    pub fn set_bushes(&mut self, place: Vec2, bushes: &[Bush]) {
        self.police.wild = Bushes { place: Some(place), all: bushes.to_vec() };
    }

    /// Whether nobody finds him where he is, who is that fast, in bushes or not, and has not been seen since he
    /// was at `middle`.
    pub(super) fn hides_him(&self, feet: Vec3, fast: f32, leaves: bool, middle: Vec2) -> bool {
        fast < QUIET && feet.xz().distance(middle) > AWAY && (leaves || self.is_behind_walls(feet, middle))
    }

    /// Whether something firm stands close to him, and one sees him neither from there nor from a street.
    fn is_behind_walls(&self, feet: Vec3, middle: Vec2) -> bool {
        let chest = feet + Vec3::Y * CHEST;
        let is_free = |way: Vec3| clear_between(&self.around, chest, chest + way);
        let ways = (0..12).map(|it| Vec2::from_angle(it as f32 / 12.0 * TAU) * WALL);
        if is_free(Vec3::Y * ROOF) && ways.filter(|it| !is_free(it.extend(0.0).xzy())).count() < WIDE {
            return false;
        }
        let is_seen = |from: Vec2, level: f32| clear_between(&self.around, from.extend(level + EYES).xzy(), chest);
        let land = self.land();
        let streets = land.roads.ways.iter().filter(|it| is_open(it)).filter_map(|it| Some((it, it.course.nearest(feet.xz())?)));
        let close = streets.filter(|(_, (_, across))| across.abs() < STREET);
        let gaps = close.flat_map(|(way, (along, _))| {
            [-ALONG, 0.0, ALONG].map(|by| way.course.at((along + by).clamp(0.0, way.course.length)))
        });
        !is_seen(middle, land.ground(middle)) && gaps.filter(|it| is_seen(it.place, it.height)).nth(GAPS).is_none()
    }
}

#[cfg(test)]
mod tests {
    use glam::{vec2, vec3};
    use rapier3d::prelude::{ColliderBuilder, Vector};

    use super::*;
    use crate::land::firm;
    use crate::ride::tests::block;
    use crate::{Controls, STEP};

    fn goes_on(play: &mut Play) {
        play.time += STEP;
        play.update(STEP, &Controls::default());
    }

    /// Plays on for so many seconds, or until they want nothing from him any more. Returns whether that is so,
    /// and whether one of them has seen him by then.
    fn waits(play: &mut Play, seconds: f32) -> (bool, bool) {
        let mut met = false;
        for _ in 0..(seconds / STEP) as usize {
            goes_on(play);
            let Some(wanted) = play.wanted() else { return (play.ending().is_none(), met) };
            met |= wanted.seen;
        }
        (false, met)
    }

    #[test]
    fn nobody_finds_him_behind_a_house_that_they_have_not_seen_him_go_to() {
        // Before they are there, and after they have seen him in the street.
        for (level, chased) in [(1, false), (3, false), (5, false), (1, true), (2, true), (4, true)] {
            let Some(mut play) = block() else { return };
            let feet = play.player().feet;
            // A house between him and the street that he comes from, in the middle of the block.
            let place = feet.xz() + vec2(0.0, 45.0);
            let house = ColliderBuilder::cuboid(9.0, 4.0, 4.0).translation(Vector::new(place.x, 4.0, place.y));
            play.around.world.insert_collider(house.collision_groups(firm()), None);
            // Yards around it, as everywhere in a town.
            for (by, half) in [(vec2(-9.0, 10.0), vec2(0.15, 8.0)), (vec2(9.0, 10.0), vec2(0.15, 8.0)), (vec2(0.0, 18.0), vec2(9.0, 0.15))] {
                let wall = ColliderBuilder::cuboid(half.x, 1.2, half.y).translation(Vector::new(place.x + by.x, 1.2, place.y + by.y));
                play.around.world.insert_collider(wall.collision_groups(firm()), None);
            }
            (0..level).for_each(|_| play.alert_police());
            if chased {
                let comes = (0..(90.0 / STEP) as usize).any(|_| {
                    goes_on(&mut play);
                    play.wanted().is_some_and(|it| it.seen)
                });
                assert!(comes, "level {level}: nobody comes");
            }
            play.put_down(place + vec2(0.0, 5.0), 0.0);
            if chased {
                // Around the corner in no time: they saw him last where he was before.
                (0..60).for_each(|_| goes_on(&mut play));
                play.police.middle = feet.xz();
            }
            let (free, met) = waits(&mut play, 110.0);
            assert!(free && !met, "level {level}, chased {chased}: free {free}, seen {met}, {:?}", play.tell_of_police());
        }
    }

    #[test]
    fn bushes_hide_him_unless_they_have_seen_him_go_in() {
        let Some(mut play) = block() else { return };
        let feet = play.player().feet;
        let bush = |at: Vec2, tall: f32| Bush { foot: vec3(at.x, 0.0, at.y), wide: 0.7 * tall, tall };
        let there = feet.xz() + vec2(0.0, 14.0);
        let level = |at: Vec2| vec3(at.x, feet.y, at.y);
        assert!(play.bushes_wanted().is_none(), "nobody looks for him");
        (0..4).for_each(|_| play.alert_police());
        assert!(play.bushes_wanted().is_some());
        let ferns = [0.0, 0.5, 1.0].map(|by| bush(there + vec2(by, 0.0), 0.6));
        play.set_bushes(there, &ferns[..1]);
        assert!(!play.police.is_in_leaves(level(there)), "a single fern hides him");
        play.set_bushes(there, &ferns);
        assert!(play.police.is_in_leaves(level(there)), "ferns all around him do not hide him");
        play.set_bushes(there, &[bush(there, 1.1)]);
        assert!(play.bushes_wanted().is_none(), "they are asked for again and again");
        // They saw him last in the street.
        let hides = |at: Vec2, fast: f32, middle: Vec2| play.hides_him(level(at), fast, play.police.is_in_leaves(level(at)), middle);
        assert!(hides(there, 0.0, feet.xz()));
        assert!(!hides(there, 4.8, feet.xz()), "he runs and nobody sees it");
        assert!(!hides(there + vec2(3.0, 0.0), 0.0, feet.xz()), "he stands in the open");
        assert!(!hides(there, 0.0, there + vec2(2.0, 0.0)), "they have seen him go in");
        play.put_down(there, 0.0);
        let (free, met) = waits(&mut play, 110.0);
        assert!(free && !met, "free {free}, seen {met}, {:?}", play.tell_of_police());
    }

    #[test]
    fn a_way_comes_by_whatever_lies_beside_it() {
        assert!((comes_by(vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(4.0, 3.0)) - 3.0).abs() < 1e-5);
        assert!((comes_by(vec2(0.0, 0.0), vec2(10.0, 0.0), vec2(14.0, 3.0)) - 5.0).abs() < 1e-5);
        assert!((comes_by(vec2(1.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 3.0)) - 2.0).abs() < 1e-5);
    }
}
