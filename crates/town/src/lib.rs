//! Towns: where houses, shops and temples stand along the streets of a scene,
//! what each of them looks like, and the poles and cables between them. All of
//! it follows from the scene, so none of it is stored.

mod alleys;
mod bureau;
mod carving;
mod dice;
mod green;
mod home;
mod layout;
mod lines;
pub mod mesh;
mod monument;
mod park;
mod parts;
mod roof;
mod shop;
mod signs;
mod street;
mod style;
mod temple;

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::{BuildingKind, HeightField, Id, Network, Pathway, Pool, Scene};

pub use layout::{Lot, Manner, setback, town_at};
pub use lines::{Cable, CableKind, Pole, PoleKind, Service};
pub use mesh::{Corner, Detail, Facts, Mesh, Plant};
pub use park::{Piece, PieceKind};

use layout::Land;
use mesh::Kit;

/// Something that belongs into the mesh of a square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Thing {
    Lot(u32),
    Pole(u32),
    Piece(u32),
}

/// A square of the world, and what stands in it.
#[derive(Clone, Debug, Default)]
pub struct Square {
    things: Vec<Thing>,
    /// A box around all of it.
    pub low: Vec3,
    pub high: Vec3,
}

/// Everything that was built in a scene.
#[derive(Clone, Debug, Default)]
pub struct Settled {
    pub lots: Vec<Lot>,
    /// What is known about the building on each lot.
    pub facts: Vec<Facts>,
    pub poles: Vec<Pole>,
    pub cables: Vec<Cable>,
    /// Benches, lamps and pavilions in parks.
    pub pieces: Vec<Piece>,
    /// What grows on boulevards, beside roads and in parks.
    pub green: Vec<Plant>,
    /// The narrow ways that lead to the houses.
    pub paths: Vec<Pathway>,
    /// The roads of the scene together with those.
    pub roads: Arc<Network>,
    /// How many buildings each town has.
    pub counts: HashMap<Id, u32>,
    /// For each level of detail, the squares that hold something.
    squares: [HashMap<(i32, i32), Square>; 4],
}

impl Settled {
    /// Side of the squares that are built in one piece, in metres: small ones for
    /// what is close, large ones for what is far away.
    pub fn side(detail: Detail) -> f32 {
        match detail {
            Detail::Near => 32.0,
            Detail::Middle => 64.0,
            Detail::Far => 128.0,
            Detail::Distant => 256.0,
        }
    }

    /// Settles the towns of a scene on its finished ground.
    pub fn new(scene: &Scene, network: &Network, heights: &HeightField, pools: &[Pool]) -> Self {
        let wanted = scene.towns.iter().any(|it| it.visible) || !scene.buildings.is_empty();
        let lined = network.ways.iter().any(|it| it.lines != studio_core::Lines::None);
        let mut green = green::boulevards(network);
        if !wanted && !lined {
            green.extend(green::weeds(network, heights));
            return Self { green, roads: Arc::new(network.clone()), ..Self::default() };
        }
        let land = Land {
            network,
            heights,
            sea: scene.sea,
            pools,
            summit: Land::summit_of(heights),
            free: Land::free_of(&scene.towns),
        };
        let taken = layout::lots(scene, &land);
        let facts = facts(&taken.lots);
        let mut paths = taken.paths.clone();
        paths.extend(alleys::spurs(&land, &taken.paths, &taken.lots, &facts));
        paths.extend(alleys::driveways(&land, &taken.lots, &facts));
        let roads = network.with_paths(&paths);
        let made = lines::lines(scene, &land, &roads, &taken, &facts);
        green.extend(green::weeds(&roads, heights));
        green.extend(green::street_trees(network, &roads, heights, &made.poles, &taken.lots, &facts));
        let (pieces, trees) = park::furnish(&taken.lots, network, heights);
        green.extend(trees);
        let mut settled = Self {
            lots: taken.lots,
            facts,
            poles: made.poles,
            cables: made.cables,
            pieces,
            green,
            paths,
            roads: Arc::new(roads),
            counts: HashMap::new(),
            squares: Default::default(),
        };
        settled.sort();
        settled
    }

    /// Single buildings on level ground, to look at them.
    pub fn of_lots(lots: Vec<Lot>) -> Self {
        let mut settled = Self {
            facts: facts(&lots),
            lots,
            ..Self::default()
        };
        settled.sort();
        settled
    }

    /// The homes that no path leads to, by their index. `network` is that of the
    /// scene, without paths.
    pub fn unreached(&self, network: &Network) -> Vec<usize> {
        alleys::unreached(network, &self.paths, &self.lots, &self.facts)
    }

    /// The building that a ray meets first, and how far it is, up to `furthest`.
    pub fn pick(&self, eye: Vec3, ray: Vec3, furthest: f32) -> Option<(f32, usize)> {
        let mut found: Option<(f32, usize)> = None;
        for (index, (lot, facts)) in self.lots.iter().zip(&self.facts).enumerate() {
            // In the axes of the lot, where it is a straight box.
            let flat = |v: Vec3| {
                let v2 = vec2(v.x, v.z);
                vec3(v2.dot(lot.right()), v.y, v2.dot(lot.into))
            };
            let middle = lot.middle();
            let from = flat(eye - vec3(middle.x, 0.0, middle.y));
            let along = flat(ray);
            let low = vec3(-0.5 * lot.width, lot.low, -0.5 * lot.depth);
            let high = vec3(0.5 * lot.width, facts.top, 0.5 * lot.depth);
            let one = (low - from) / along;
            let other = (high - from) / along;
            let enter = one.min(other).max_element().max(0.0);
            let leave = one.max(other).min_element();
            let limit = found.map_or(furthest, |it| it.0);
            if enter <= leave && enter < limit {
                found = Some((enter, index));
            }
        }
        found
    }

    fn sort(&mut self) {
        self.counts.clear();
        for lot in &self.lots {
            *self.counts.entry(lot.owner).or_default() += 1;
        }
        let mut all: Vec<(Vec2, Thing, Vec3, Vec3)> = Vec::new();
        for (index, (lot, facts)) in self.lots.iter().zip(&self.facts).enumerate() {
            let reach = vec2(lot.width, lot.depth).length() * 0.5 + 1.5;
            let middle = lot.middle();
            // From far away the points on its roofs are left out.
            let top = facts.top + 3.0;
            all.push((
                middle,
                Thing::Lot(index as u32),
                vec3(middle.x - reach, lot.low - 1.0, middle.y - reach),
                vec3(middle.x + reach, top, middle.y + reach),
            ));
        }
        for (index, pole) in self.poles.iter().enumerate() {
            let place = vec2(pole.foot.x, pole.foot.z);
            all.push((
                place,
                Thing::Pole(index as u32),
                pole.foot - vec3(3.0, 0.5, 3.0),
                pole.foot + vec3(3.0, pole.tall + 1.0, 3.0),
            ));
        }
        for (index, piece) in self.pieces.iter().enumerate() {
            let [reach, tall] = piece.kind.size();
            all.push((
                vec2(piece.foot.x, piece.foot.z),
                Thing::Piece(index as u32),
                piece.foot - vec3(reach, 0.5, reach),
                piece.foot + vec3(reach, tall, reach),
            ));
        }
        for (squares, detail) in self.squares.iter_mut().zip(Detail::ALL) {
            squares.clear();
            for (place, thing, low, high) in &all {
                let cell = (*place / Self::side(detail)).floor().as_ivec2();
                let square = squares.entry((cell.x, cell.y)).or_insert_with(|| Square {
                    things: Vec::new(),
                    low: Vec3::MAX,
                    high: Vec3::MIN,
                });
                square.things.push(*thing);
                square.low = square.low.min(*low);
                square.high = square.high.max(*high);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lots.is_empty() && self.poles.is_empty()
    }

    pub fn squares(&self, detail: Detail) -> &HashMap<(i32, i32), Square> {
        &self.squares[detail as usize]
    }

    /// Builds everything in a square, as finely as asked.
    pub fn mesh(&self, detail: Detail, square: (i32, i32)) -> Mesh {
        let mut mesh = Mesh::default();
        if let Some(square) = self.squares(detail).get(&square) {
            for thing in &square.things {
                match *thing {
                    Thing::Lot(index) => build(&mut mesh, detail, &self.lots[index as usize]),
                    Thing::Pole(index) => raise(&mut mesh, detail, &self.poles[index as usize]),
                    Thing::Piece(index) => {
                        let piece = &self.pieces[index as usize];
                        Kit::new(&mut mesh, detail, piece.foot, -piece.ahead).furniture(piece);
                    }
                }
            }
        }
        mesh.facts = Facts::default();
        mesh
    }

    /// How far every place is from the nearest lot, and how much of a city it is
    /// there, for plants and for the ground. Two bytes for each of `side` by
    /// `side` places in a world `size` metres wide. The land of parks does not
    /// count as built on: there the second byte is larger by [`Self::LAWN`].
    pub fn map(&self, size: f32, side: usize) -> Vec<[u8; 2]> {
        let mut map = vec![[u8::MAX, 0]; side * side];
        let spacing = size / side as f32;
        let corner = -0.5 * size;
        // Parks come last, and add their lawns to what is there.
        let (parks, built): (Vec<&Lot>, Vec<&Lot>) = self.lots.iter().partition(|it| it.kind.is_green());
        for lot in built.into_iter().chain(parks) {
            let corners = lot.corners();
            let low = corners.into_iter().fold(Vec2::MAX, Vec2::min) - Self::FURTHEST;
            let high = corners.into_iter().fold(Vec2::MIN, Vec2::max) + Self::FURTHEST;
            let cell = |metres: f32| ((metres - corner) / spacing).floor().clamp(0.0, side as f32 - 1.0) as usize;
            for z in cell(low.y)..=cell(high.y) {
                for x in cell(low.x)..=cell(high.x) {
                    let place = (vec2(x as f32, z as f32) + 0.5) * spacing + corner;
                    let distance = lot.distance(place);
                    if lot.kind.is_green() {
                        let here = &mut map[z * side + x][1];
                        if distance < 0.0 && *here < Self::LAWN {
                            *here += Self::LAWN;
                        }
                        continue;
                    }
                    let share = (distance - Self::NEAREST) / (Self::FURTHEST - Self::NEAREST);
                    let byte = (share.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let here = &mut map[z * side + x];
                    if byte < here[0] {
                        *here = [byte, (lot.manner.urban * f32::from(u8::MAX - Self::LAWN)) as u8];
                    }
                }
            }
        }
        map
    }

    /// The second byte of the map holds how much of a city it is below this, or
    /// above it where there is a lawn. Matches lots.wgsl.
    pub const LAWN: u8 = 165;
    /// The distances that the first and the last value of the map stand for.
    pub const NEAREST: f32 = -4.0;
    pub const FURTHEST: f32 = 8.0;
}

/// Builds every building once, as coarsely as possible, for what others need to
/// know about it.
fn facts(lots: &[Lot]) -> Vec<Facts> {
    let workers = std::thread::available_parallelism().map_or(4, |it| it.get()).min(6);
    let share = lots.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let jobs: Vec<_> = lots
            .chunks(share)
            .map(|lots| {
                scope.spawn(move || {
                    let mut mesh = Mesh::default();
                    let each = lots.iter().map(|lot| {
                        mesh.corners.clear();
                        mesh.indices.clear();
                        mesh.small.clear();
                        build(&mut mesh, Detail::Distant, lot);
                        let heights = mesh.corners.iter().map(|it| it.position[1]);
                        mesh.facts.top = heights.fold(lot.level + 1.0, f32::max);
                        std::mem::take(&mut mesh.facts)
                    });
                    each.collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter()
            .flat_map(|job| job.join().expect("buildings can be built"))
            .collect()
    })
}

/// Builds what stands on a lot.
pub fn build(mesh: &mut Mesh, detail: Detail, lot: &Lot) {
    let origin = vec3(lot.front.x, lot.level, lot.front.y);
    let mut kit = Kit::new(mesh, detail, origin, lot.into);
    match lot.kind {
        BuildingKind::Compound => home::compound(&mut kit, lot),
        BuildingKind::House => home::house(&mut kit, lot),
        BuildingKind::Villa => home::villa(&mut kit, lot),
        BuildingKind::Cottage => home::cottage(&mut kit, lot),
        BuildingKind::Shophouses => shop::shophouses(&mut kit, lot),
        BuildingKind::Warung => shop::warung(&mut kit, lot),
        BuildingKind::MiniMart => shop::mini_mart(&mut kit, lot),
        BuildingKind::Guesthouse => shop::guesthouse(&mut kit, lot),
        BuildingKind::Office if bureau::is_grand(lot) => bureau::bureau(&mut kit, lot),
        BuildingKind::Office => shop::office(&mut kit, lot),
        BuildingKind::Cafe => shop::cafe(&mut kit, lot),
        BuildingKind::Temple => temple::temple(&mut kit, lot),
        BuildingKind::Hall => temple::hall(&mut kit, lot),
        BuildingKind::TollGate => temple::toll_gate(&mut kit, lot),
        BuildingKind::Billboard => signs::billboard(&mut kit, lot),
        BuildingKind::Unfinished => home::unfinished(&mut kit, lot),
        BuildingKind::Monument => monument::monument(&mut kit, lot),
        // What stands in it follows from its lanes. See `park::furnish`.
        BuildingKind::Park => {}
        BuildingKind::Field => park::field(&mut kit, lot),
        BuildingKind::Square => park::square(&mut kit, lot),
    }
}

fn raise(mesh: &mut Mesh, detail: Detail, pole: &Pole) {
    // Poles are thin, and still they are what one sees above the roofs.
    let detail = match detail {
        Detail::Distant => return,
        Detail::Far => Detail::Far,
        other => other,
    };
    // A kit whose axes are those of the world.
    let mut kit = Kit::new(mesh, detail, pole.foot, vec2(0.0, 1.0));
    kit.facing(-1.0).pole(pole);
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{Lines, Road, RoadKind, RoadPoint, Town};

    /// A town at two streets that cross, on level ground.
    fn town(mess: f32) -> (Scene, HeightField) {
        let mut scene = Scene::new(1024.0);
        let road = |id: u32, places: [(f32, f32); 2]| {
            let points = places.map(|(x, z)| RoadPoint { place: vec2(x, z), height: 10.0, bridge: false });
            Road { id: Id(id), ..Road::new(RoadKind::Street, points.to_vec()) }
        };
        scene.roads = vec![
            road(901, [(-200.0, 0.0), (200.0, 0.0)]),
            road(902, [(0.0, -180.0), (0.0, 180.0)]),
        ];
        scene.towns = vec![Town { id: Id(903), mess, ..Town::new("Desa", Vec2::ZERO, 220.0) }];
        let ground = HeightField::new(1024.0, 1025, vec![10.0; 1025 * 1025]);
        (scene, ground)
    }

    fn settled(scene: &Scene, ground: &HeightField) -> Settled {
        Settled::new(scene, &Network::of(scene), ground, &[])
    }

    #[test]
    fn every_house_has_a_cable_for_telecom_and_one_for_electricity() {
        let (mut scene, ground) = town(0.4);
        let built = settled(&scene, &ground);
        assert!(built.lots.len() > 120);
        for service in [Service::Telecom, Service::Power] {
            for lot in 0..built.lots.len() as u32 {
                // Nobody lives in a billboard.
                if built.lots[lot as usize].kind == BuildingKind::Billboard {
                    continue;
                }
                let mut own = built.cables.iter().filter(|it| it.serves == Some((lot, service)));
                let cable = own.next().unwrap_or_else(|| panic!("lot {lot} has no {service:?}"));
                // It ends at the house, and begins at a pole.
                assert!(built.facts[lot as usize].hooks.iter().any(|it| it.distance(cable.to) < 0.5));
                assert!(built.poles.iter().any(|it| it.foot.with_y(0.0).distance(cable.from.with_y(0.0)) < 1.0));
            }
        }
        // Without lines there are neither poles nor cables, but still houses.
        for road in &mut scene.roads {
            road.lines = Lines::None;
        }
        let bare = settled(&scene, &ground);
        assert!(bare.poles.is_empty() && bare.cables.is_empty() && !bare.lots.is_empty());
    }

    #[test]
    fn messy_towns_have_more_cables() {
        let count = |mess| {
            let (scene, ground) = town(mess);
            settled(&scene, &ground).cables.len()
        };
        assert!(count(1.0) > count(0.0) * 3 / 2);
    }

    #[test]
    fn poles_stand_beside_the_road_and_outside_of_every_lot() {
        let (scene, ground) = town(0.8);
        let network = Network::of(&scene);
        let built = settled(&scene, &ground);
        for pole in &built.poles {
            let place = vec2(pole.foot.x, pole.foot.z);
            assert!(network.at(place).is_none_or(|near| near.edge > 0.2), "{place}");
            assert!(built.lots.iter().all(|lot| lot.distance(place) > 0.0), "{place}");
        }
    }

    /// A piece of land for a kind of building. No two seeds have the same.
    fn some_lot(kind: BuildingKind, seed: u32) -> Lot {
        let size = kind.size();
        Lot {
            owner: Id::default(),
            kind,
            seed,
            front: vec2(100.0, 50.0),
            into: Vec2::from_angle(seed as f32),
            width: size.x * (0.8 + 0.05 * (seed % 12) as f32),
            depth: size.y * (1.2 - 0.04 * (seed % 12) as f32),
            level: 10.4,
            low: 10.0,
            street: 10.1,
            uphill: vec2(0.3, -0.9).normalize(),
            manner: Manner { tradition: 0.5, floors: 1.0 + (seed % 4) as f32, urban: 0.5, mess: 0.5, signs: 1.0 },
            inner: seed.is_multiple_of(3) && kind != BuildingKind::TollGate,
            in_park: seed.is_multiple_of(5),
            verge: 1.0 + 0.2 * (seed % 5) as f32,
            hand: seed * 7,
        }
    }

    /// Whoever walks up to a house must not see its signs or its colours change.
    #[test]
    fn buildings_look_the_same_from_near_and_far() {
        use std::collections::HashSet;
        let mut problems = Vec::new();
        for kind in BuildingKind::ALL {
            for seed in 0..40 {
                let lot = some_lot(kind, seed);
                let seen = |detail: Detail| {
                    let mut mesh = Mesh::default();
                    build(&mut mesh, detail, &lot);
                    // Signs by their page and the part of it they show, roofs by their colour.
                    let part = |it: f32| (it * 4.0).floor() as i32;
                    let about = mesh.corners.iter().filter_map(|it| match it.look[0] {
                        mesh::look::SIGN => Some((u32::from(it.look[1]), [part(it.uv[0]), part(it.uv[1]), 0, 0])),
                        mesh::look::TILES | mesh::look::FINE_TILES | mesh::look::IRON => {
                            let [r, g, b, _] = it.tint.map(i32::from);
                            Some((1000 + u32::from(it.look[0]), [r, g, b, 0]))
                        }
                        _ => None,
                    });
                    about.collect::<HashSet<_>>()
                };
                let mut near = seen(Detail::Near);
                for detail in [Detail::Middle, Detail::Far] {
                    let far = seen(detail);
                    if let Some(new) = far.difference(&near).next() {
                        problems.push(format!("{kind:?} {seed}: {new:?} only at {detail:?}"));
                    }
                    near = far;
                }
            }
        }
        assert!(problems.is_empty(), "{} differ:\n{}", problems.len(), problems.join("\n"));
    }

    #[test]
    fn every_kind_of_building_can_be_built_at_every_distance() {
        for kind in BuildingKind::ALL {
            for seed in 0..12 {
                let lot = some_lot(kind, seed);
                let mut last = usize::MAX;
                for detail in Detail::ALL {
                    let mut mesh = Mesh::default();
                    build(&mut mesh, detail, &lot);
                    // Seen from the other end of town a park has nothing but trees.
                    let bare = kind == BuildingKind::Park || (kind == BuildingKind::Field && detail > Detail::Middle);
                    assert!(bare || !mesh.is_empty(), "{kind:?} {detail:?}");
                    assert!(mesh.triangles() <= last, "{kind:?} {detail:?}");
                    last = mesh.triangles();
                    let whole = mesh.corners.iter().all(|it| it.position.iter().chain(&it.uv).all(|it| it.is_finite()));
                    assert!(whole, "{kind:?} {detail:?} {seed}");
                    let count = mesh.corners.len() as u32;
                    assert!(mesh.indices.iter().chain(&mesh.small).all(|it| *it < count));
                    // Nothing sticks far out of its land.
                    for corner in &mesh.corners {
                        let place = vec2(corner.position[0], corner.position[2]);
                        assert!(lot.distance(place) < 4.0, "{kind:?} {detail:?} {seed}: {}", lot.distance(place));
                    }
                }
            }
        }
    }
}
