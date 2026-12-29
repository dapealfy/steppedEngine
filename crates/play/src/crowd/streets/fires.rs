//! What people in the streets make of something that burns, and what an explosion does to them.
//! Whoever is close to a fire runs until they are far enough away from it. Others stop there,
//! look at it and film it.

use super::*;
use crate::crowd::ragdoll::FALLS;

/// Closer to a fire than this nobody stays, in metres, and those with less nerve keep up to so much
/// further away.
const KEEPS: f32 = 9.0;
const SHY: f32 = 6.0;
/// Whoever runs from it goes on for so much longer.
const BEYOND: f32 = 3.5;
/// From so far away people stop to look at it, and they hear an explosion from this far.
const GAPES: f32 = 36.0;
const HEARD: f32 = 75.0;
/// Whoever is thrown as fast as this, in metres a second, hardly ever gets up again. The first is for
/// somebody whom an explosion only just reaches.
const HURTS: [f32; 2] = [5.0, 20.0];

impl Streets {
    /// Lets everybody notice the cars that burn or are about to: the number of each, and where it stands on
    /// the ground. Called a few times a second.
    pub(crate) fn mind_fires(&mut self, around: &Surroundings, fires: &[(u32, Vec3)]) {
        for it in self.people.iter_mut().filter(|it| it.down.is_none()) {
            let at = it.at();
            let near = fires.iter().filter(|fire| (fire.1.y - at.y).abs() < 5.0).map(|fire| (fire, fire.1.distance(at))).min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((&(key, place), away)) = near else {
                it.leaves_the_heat(&around.land);
                continue;
            };
            let keeps = KEEPS + SHY * (1.0 - it.mind.nature.nerve);
            let flat = vec2(place.x, place.z);
            if away < keeps {
                if it.heat.is_none() && it.luck.chance(0.45) {
                    it.mind.say(if it.luck.chance(0.6) { Cue::OhGod } else { Cue::Help });
                }
                it.heat = Some((flat, keeps + BEYOND));
                it.circle = None;
            } else if it.heat.is_some_and(|(at, reach)| at.distance(it.steering.place) > reach) {
                it.leaves_the_heat(&around.land);
            }
            if away < GAPES && it.heat.is_none() && it.saw != Some(key) && !it.contact.busy() {
                it.saw = Some(key);
                it.happened = flat;
                it.startled = (place + Vec3::Y, it.luck.between(3.0, 7.0));
                it.mind.sees_fire();
            }
        }
    }

    /// Something explodes at a place: whoever is within `reach` metres of it and has no wall in between
    /// is thrown away from it, as fast as `fast` right beside it. Everybody else runs.
    pub(crate) fn blast(&mut self, around: &mut Surroundings, at: Vec3, reach: f32, fast: f32) {
        let danger = vec2(at.x, at.z);
        let mut thrown = Vec::new();
        for it in &mut self.people {
            let chest = it.at() + Vec3::Y * if it.down.is_some() { 0.3 } else { 1.1 };
            let away = (chest.distance(at) - 0.7).max(0.0);
            if away > reach || is_walled(around, at + Vec3::Y * 0.6, chest) {
                if away < HEARD && it.down.is_none() {
                    it.startled = (at, it.luck.between(3.0, 7.0));
                    if away < 0.6 * HEARD && it.luck.chance(0.8) {
                        let seconds = it.luck.between(4.0, 9.0);
                        it.run_from(&around.land, danger, seconds);
                    }
                }
                continue;
            }
            let share = 1.0 - away / reach;
            let out = vec2(chest.x - at.x, chest.z - at.z).normalize_or(Vec2::X);
            let out = vec3(out.x, 0.0, out.y);
            let speed = fast * (0.35 + 0.65 * share) * it.luck.between(0.85, 1.15);
            let flies = out * 0.85 * speed + Vec3::Y * 0.52 * speed;
            // Their feet stay behind, and they turn over backwards or forwards.
            let spin = Vec3::Y.cross(out) * 0.30 * speed + Vec3::Y * it.luck.between(-1.5, 1.5);
            it.is_flung(around, flies, spin, HURTS[0] + (HURTS[1] - HURTS[0]) * share);
            thrown.push((it.number, it.steering.place, speed));
        }
        self.hits += thrown.len();
        for (number, place, speed) in thrown {
            self.hit = Some(number);
            self.mind_hit(number, place, speed, false);
        }
    }

    /// An explosion takes so much of the player's health, which is seen in a fight.
    pub(crate) fn hurts_him(&mut self, much: f32) {
        self.encounter.is_hurt(much);
    }
}

impl Passerby {
    /// Away from something that burns before anything else, as long as they are too close to it.
    pub(super) fn escapes(&mut self) -> Option<Vec2> {
        let (at, reach) = self.heat?;
        let apart = self.steering.place - at;
        if apart.length() > reach {
            return None;
        }
        // As fast as whoever runs from something else, and as quick to turn.
        self.flees = self.flees.max(0.4);
        self.faces = None;
        Some(apart.normalize_or(Vec2::X) * (self.runs + 0.4))
    }

    /// Far enough: they go on for a moment, and then turn round.
    fn leaves_the_heat(&mut self, land: &Land) {
        let Some((at, _)) = self.heat.take() else { return };
        let seconds = self.luck.between(0.6, 2.2);
        self.run_from(land, at, seconds);
    }

    /// The physics has them from now on, who are thrown at this speed and turn like that. That is
    /// as bad for them as a car that hits them at `hurt` metres a second.
    pub(super) fn is_flung(&mut self, around: &mut Surroundings, flies: Vec3, spin: Vec3, hurt: f32) {
        if !matches!(self.down, Some(Down::Falls(_))) {
            self.knocked_out(around, Vec2::ZERO);
        }
        if let Some(Down::Falls(ragdoll)) = &self.down {
            ragdoll.toss(around, flies, spin);
        }
        self.hurt = self.hurt.max(hurt).max(FALLS);
        self.heat = None;
    }
}

/// Whether a house stands between two places.
fn is_walled(around: &Surroundings, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length().max(1e-3);
    let wall = |_: ColliderHandle, it: &Collider| it.user_data == kind::HOUSES;
    let filter = QueryFilter::only_fixed().exclude_sensors().predicate(&wall);
    around.world.cast_ray(&Ray::new(to_physics(from), to_physics(way / far)), far, true, filter).is_some()
}
