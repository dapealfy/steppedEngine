//! Whether one can fish at all waters of the island. That takes the whole island, so it is only done if
//! somebody asks for it:
//! `cargo test --release -p studio-play --lib he_fishes_the_island -- --ignored --nocapture`

use studio_core::Scene;

use super::*;
use crate::Start;

/// So many places at each water that are looked at, in metres from one to the next.
const EVERY: f32 = 15.0;

/// A place in some water, and which way it is from there to the bank.
type Bank = (Vec2, Vec2);

impl Play {
    /// The closest dry place on a way that leads out of some water, if one can stand there, and what he
    /// finds to fish in once he has turned around there.
    fn fishes_from(&mut self, water: Vec2, out: Vec2) -> Option<(Vec3, Option<Spot>)> {
        let land = &self.around.land;
        let dry = |at: Vec2| land.water(at).is_none() && land.ground(at + 0.5 * out) - land.ground(at) < 0.6;
        let at = (0..40).map(|it| water + 0.4 * it as f32 * out).find(|at| dry(*at))?;
        let feet = vec3(at.x, land.ground(at), at.y);
        self.person.put(feet, 0.0);
        self.follow.aim.x = heading_of(vec3(-out.x, 0.0, -out.y));
        Some((feet, self.fishing_spot()))
    }
}

#[test]
#[ignore = "takes the whole island"]
fn he_fishes_the_island() {
    let mut play = Play::new(crate::climb::island::island(), Start::Looking { eye: vec3(1157.0, 60.0, -2231.0), forward: Vec3::NEG_Z });
    let land = &play.around.land;
    let round = |it: usize| Vec2::from_angle(TAU * it as f32 / 180.0);
    let mut all: Vec<(String, bool, Vec<Bank>)> = Vec::new();
    for way in land.roads.ways.iter().filter(|it| it.river) {
        let name = Scene::island().rivers.into_iter().find(|it| it.id == way.id).map_or("?".into(), |it| it.name);
        let stations = (0..(way.course.length / EVERY) as usize).map(|it| way.course.at(EVERY * it as f32));
        all.push((name, false, stations.flat_map(|it| [(it.place, it.right()), (it.place, -it.right())]).collect()));
    }
    for (pool, lake) in land.pools.iter().zip(Scene::island().lakes) {
        let shore = |out: Vec2| (0..).map(|it| lake.place + 2.0 * it as f32 * out).find(|at| land.water(*at) != Some(pool.surface)).unwrap();
        all.push((lake.name, false, (0..180).map(|it| (shore(round(it)) - 2.0 * round(it), round(it))).collect()));
    }
    let coast = |out: Vec2| (0..).map(|it| (4000.0 - 4.0 * it as f32) * out).find(|at| land.water(*at).is_none()).unwrap();
    all.push(("The sea".into(), true, (0..180).map(|it| (coast(round(it)) + 4.0 * round(it), -round(it))).collect()));
    for (name, sea, places) in all {
        let banks: Vec<_> = places.iter().filter_map(|it| play.fishes_from(it.0, it.1)).collect();
        let good: Vec<_> = banks.iter().filter(|it| it.1.is_some_and(|it| it.sea == sea)).collect();
        let low = good.iter().min_by(|a, b| a.0.y.total_cmp(&b.0.y).then(a.0.x.total_cmp(&b.0.x)));
        let share = 100 * good.len() / banks.len().max(1);
        println!("{name}: {share} % of {} banks, for example {:.1?}", banks.len(), low.map(|it| (it.0, it.1.unwrap().heading.to_degrees())));
    }
    let settled = play.around.land.settled.clone();
    for (lot, facts) in settled.lots.iter().zip(&settled.facts) {
        let place = facts.market.or(facts.register).filter(|_| matches!(lot.kind, BuildingKind::MiniMart | BuildingKind::GasStation | BuildingKind::Harbour));
        let Some(place) = place else { continue };
        play.person.put(place - Vec3::Y * if facts.market.is_some() { 0.0 } else { 1.05 }, 0.0);
        println!("{:?} at {place:.1}: {:?}", lot.kind, play.counter());
    }
}
