//! Parts of buildings that move, or that the story lights: they are drawn anew in every frame
//! instead of with the building around them. The story says how far they are open or lit. Without
//! a word from it, some doors open by themselves for whoever comes close. Nobody gets through one
//! that is shut. The ferry in the harbour is one of them too, for one day it leaves.

use glam::{Vec2, Vec3, Vec3Swizzles, vec3};
use rapier3d::prelude::{ColliderBuilder, ColliderHandle};
use studio_core::BuildingKind;
use studio_town::{Detail, Lot, Mesh, cinema, harbour, komang, pawnshop};

use crate::land::{Land, Surroundings, firm, hulls, kind};
use crate::math::pose;

/// From this far away one sees nothing more of them, or of a ferry, and runs into none of them.
const SEEN: f32 = 120.0;
const AT_SEA: f32 = 1500.0;
/// A door opens once somebody is this close to its middle, and shuts beyond the second distance.
const CLOSE: [f32; 2] = [1.5, 2.4];
/// Seconds from shut to open.
const TAKES: f32 = 0.8;

/// What a part does while the story says nothing about it.
#[derive(Clone, Copy, PartialEq)]
enum Alone {
    /// It is a door that opens for whoever comes close.
    Opens,
    /// It stays like this, from 0 for shut or dark to 1.
    Stays(f32),
}

struct Part {
    /// What the story calls it.
    name: &'static str,
    kind: BuildingKind,
    /// Given how far it is open or lit now, and as it was drawn last.
    draw: fn(&mut Mesh, &Lot, [f32; 2]),
    seen: f32,
    alone: Alone,
    /// What it closes on its lot, each from its lowest corner to its highest one.
    holes: &'static [[Vec3; 2]],
    /// Everything else that is solid as long as nobody gets through.
    body: Option<fn(&mut Mesh, &Lot)>,
    /// One gets through once it is open this far.
    passes: f32,
}

const fn hole([x, z, wide, high]: [f32; 4], floor: f32) -> [Vec3; 2] {
    [vec3(x - 0.05, floor, z), vec3(x + 0.05, floor + high, z + wide)]
}

const ROOM: [Vec3; 2] = hole(komang::ROOM_DOOR, komang::FLOOR);
const ENTRANCE: [[Vec3; 2]; 2] = [cinema::HOLES[0], cinema::HOLES[1]];

/// A door, or something like one, that stays shut and solid until the story opens it.
const fn door(name: &'static str, kind: BuildingKind, draw: fn(&mut Mesh, &Lot, [f32; 2]), holes: &'static [[Vec3; 2]]) -> Part {
    Part { name, kind, draw, seen: SEEN, alone: Alone::Stays(0.0), holes, body: None, passes: 0.35 }
}

const PARTS: [Part; 6] = [
    Part { alone: Alone::Opens, ..door("door.komang", BuildingKind::Komang, |mesh, lot, it| komang::room_door(mesh, lot, it[0]), &[ROOM]) },
    door("door.utara", BuildingKind::Cinema, |mesh, lot, it| cinema::doors(mesh, lot, it[0]), &ENTRANCE),
    door("door.utara.back", BuildingKind::Cinema, |mesh, lot, it| cinema::back_door(mesh, lot, it[0]), &[cinema::HOLES[2]]),
    door("letters.utara", BuildingKind::Cinema, |mesh, lot, it| cinema::letters(mesh, lot, it[0]), &[]),
    Part {
        alone: Alone::Stays(1.0),
        passes: 0.8,
        ..door("shutter.gadai", BuildingKind::Pawnshop, |mesh, lot, it| pawnshop::shutter(mesh, lot, it[0]), &[pawnshop::HOLE])
    },
    Part { seen: AT_SEA, body: Some(|mesh, lot| harbour::ferry(mesh, Detail::Far, lot, 0.0)), passes: 1e-4, ..door("berth", BuildingKind::Harbour, ferry, &[]) },
];

/// The ferry with its place in the frame before, so that it is not blurred on its way.
fn ferry(mesh: &mut Mesh, lot: &Lot, [now, before]: [f32; 2]) {
    let first = mesh.props.len();
    harbour::ferry(mesh, Detail::Near, lot, now);
    let mut then = Mesh::default();
    harbour::ferry(&mut then, Detail::Near, lot, before);
    for (it, then) in mesh.props[first..].iter_mut().zip(&then.props) {
        it.before = then.now;
    }
}

/// How one of them is right now.
#[derive(Clone, Default)]
struct State {
    /// From 0 for shut or dark to 1.
    share: f32,
    drawn: f32,
    told: Option<f32>,
    /// What stops people while it is shut.
    stops: Vec<ColliderHandle>,
}

pub(crate) struct Moving {
    /// The number of its building among all lots, if there is one.
    lots: [Option<usize>; PARTS.len()],
    states: [State; PARTS.len()],
}

impl Moving {
    pub fn new(land: &Land) -> Self {
        let lots = PARTS.each_ref().map(|part| land.settled.lots.iter().position(|it| it.kind == part.kind));
        let states = PARTS.each_ref().map(|part| match part.alone {
            Alone::Opens => State::default(),
            Alone::Stays(share) => State { share, drawn: share, ..State::default() },
        });
        Self { lots, states }
    }

    /// Asks the story how far each of them is open or lit.
    pub fn hear(&mut self, share: impl Fn(&str) -> Option<f32>) {
        for (state, part) in self.states.iter_mut().zip(&PARTS) {
            state.told = share(part.name);
        }
    }

    /// Moves them on while somebody stands there.
    pub fn go_on(&mut self, around: &mut Surroundings, feet: Vec3, seconds: f32) {
        let land = around.land.clone();
        for ((state, part), lot) in self.states.iter_mut().zip(&PARTS).zip(self.lots) {
            let Some(lot) = lot.map(|it| &land.settled.lots[it]) else { continue };
            let away = |[low, high]: &[Vec3; 2]| place(lot, 0.5 * (*low + *high)).distance(feet + Vec3::Y);
            let away = part.holes.iter().map(away).fold(f32::INFINITY, f32::min);
            state.share = match (state.told, part.alone) {
                (Some(told), _) => told.clamp(0.0, 1.0),
                (None, Alone::Stays(share)) => share,
                (None, Alone::Opens) => {
                    let step = seconds / TAKES;
                    let open = away < CLOSE[usize::from(state.share > 0.0)];
                    (state.share + if open { step } else { -step }).clamp(0.0, 1.0)
                }
            };
            let away = part.body.map_or(away, |_| lot.distance(feet.xz()));
            let stops = state.share < part.passes && away < SEEN;
            if stops && state.stops.is_empty() {
                state.stops = part.holes.iter().map(|hole| around.world.insert_collider(plug(lot, hole), None)).collect();
                if let Some(body) = part.body {
                    let mut mesh = Mesh::default();
                    body(&mut mesh, lot);
                    state.stops.extend(hulls(&mesh).map(|it| around.world.insert_collider(it, None)));
                }
            } else if !stops {
                state.stops.drain(..).for_each(|it| _ = around.world.remove_collider(it));
            }
        }
    }

    /// Adds them to what is drawn around a place.
    pub fn show(&mut self, mesh: &mut Mesh, land: &Land, around: Vec2) {
        for ((state, part), lot) in self.states.iter_mut().zip(&PARTS).zip(self.lots) {
            if let Some(lot) = lot.map(|it| &land.settled.lots[it]).filter(|it| it.distance(around) < part.seen) {
                (part.draw)(mesh, lot, [state.share, state.drawn]);
                state.drawn = state.share;
            }
        }
    }
}

/// What fills a hole while it is shut.
fn plug(lot: &Lot, [low, high]: &[Vec3; 2]) -> ColliderBuilder {
    let half = 0.5 * (*high - *low);
    let turn = glam::Quat::from_rotation_y(lot.into.x.atan2(lot.into.y));
    let body = ColliderBuilder::cuboid(half.x, half.y, half.z).position(pose(place(lot, *low + half), turn));
    body.user_data(kind::HOUSES).collision_groups(firm())
}

/// Where a place on a lot is in the world.
fn place(lot: &Lot, at: Vec3) -> Vec3 {
    let plan = lot.at(at.x, at.z);
    vec3(plan.x, lot.level + at.y, plan.y)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::vec2;
    use rapier3d::prelude::{QueryFilter, Ray};
    use studio_core::{Building, HeightField, Network, Scene};
    use studio_town::Settled;

    use super::*;
    use crate::math::to_physics;

    fn land(kind: BuildingKind) -> Arc<Land> {
        let mut scene = Scene::new(1024.0);
        scene.buildings.push(Building::new(kind, vec2(20.0, -10.0), 200.0, 1));
        let heights = Arc::new(HeightField::level(1024.0, 65));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        Arc::new(Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Default::default() })
    }

    /// Goes through all holes: which part, its lot, and the middle and both sides of the doorway.
    fn each_hole(mut test: impl FnMut(&mut Moving, &mut Surroundings, usize, [Vec3; 3])) {
        for (index, part) in PARTS.iter().enumerate() {
            for [low, high] in part.holes {
                let mut around = Surroundings::new(land(part.kind));
                let mut moving = Moving::new(&around.land);
                let lot = around.land.settled.lots[moving.lots[index].expect("it stands there")];
                let middle = 0.5 * (*low + *high);
                // Across its thinnest side.
                let across = if high.x - low.x < high.z - low.z { Vec3::X } else { Vec3::Z };
                test(&mut moving, &mut around, index, [middle, middle - across, middle + across].map(|it| place(&lot, it)));
            }
        }
    }

    /// Whether something stands between two places.
    fn blocked(around: &mut Surroundings, [_, from, to]: [Vec3; 3]) -> bool {
        around.world.step();
        let ray = Ray::new(to_physics(from), to_physics(to - from));
        around.world.cast_ray(&ray, 1.0, true, QueryFilter::default()).is_some()
    }

    /// Somebody stands so far away from a doorway for a while.
    fn stand(moving: &mut Moving, around: &mut Surroundings, [middle, from, _]: [Vec3; 3], away: f32) {
        let feet = middle + (from - middle).normalize() * away - Vec3::Y;
        (0..90).for_each(|_| moving.go_on(around, feet, 1.0 / 60.0));
    }

    #[test]
    fn some_doors_open_for_whoever_comes_close_and_stay_open_around_them() {
        each_hole(|moving, around, index, at| {
            if PARTS[index].alone != Alone::Opens {
                return;
            }
            stand(moving, around, at, 8.0);
            assert!(blocked(around, at) && moving.states[index].share == 0.0, "{}", PARTS[index].name);
            stand(moving, around, at, 1.2);
            assert!(!blocked(around, at) && moving.states[index].share == 1.0, "{}", PARTS[index].name);
            stand(moving, around, at, 0.0);
            assert!(!blocked(around, at) && moving.states[index].share == 1.0, "{}", PARTS[index].name);
        });
    }

    #[test]
    fn the_story_opens_and_shuts_all_of_them() {
        each_hole(|moving, around, index, at| {
            for share in [0.0, 1.0, 0.0] {
                moving.hear(|name| (name == PARTS[index].name).then_some(share));
                stand(moving, around, at, 1.0);
                assert_eq!(blocked(around, at), share == 0.0, "{} {share}", PARTS[index].name);
            }
            // It goes back to what it does alone.
            moving.hear(|_| None);
            stand(moving, around, at, 8.0);
            assert_eq!(blocked(around, at), PARTS[index].alone != Alone::Stays(1.0), "{}", PARTS[index].name);
        });
    }

    #[test]
    fn everything_that_moves_is_drawn_and_only_close_by() {
        for (index, part) in PARTS.iter().enumerate() {
            let land = land(part.kind);
            let mut moving = Moving::new(&land);
            // The ferry is gone once it has left.
            moving.states[index].share = if part.body.is_some() { 0.0 } else { 1.0 };
            let lot = &land.settled.lots[moving.lots[index].unwrap()];
            let mut shown = |away: f32| {
                let mut mesh = Mesh::default();
                moving.show(&mut mesh, &land, lot.front - lot.into * away);
                mesh
            };
            assert!(!shown(5.0).is_empty() && shown(part.seen + 100.0).is_empty(), "{}", part.name);
        }
    }
}
