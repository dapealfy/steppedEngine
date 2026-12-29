//! Towns: where houses, shops and temples stand along the streets of a scene,
//! what each of them looks like, and the poles and cables between them. All of
//! it follows from the scene, so none of it is stored.

mod alleys;
mod airport;
pub mod beach;
mod belongings;
mod boutique;
mod bureau;
mod cafe;
mod canang;
mod carving;
pub mod cinema;
mod cliff_temple;
pub mod club;
mod dice;
mod facade;
mod fights;
mod ghosts;
pub mod fish;
mod floorplan;
mod forecourt;
mod dewata;
mod fleamarket;
mod gig;
mod furniture;
mod grading;
mod green;
mod handwriting;
pub mod harbour;
mod held;
pub mod heliport;
mod home;
mod houses;
mod inside;
pub mod komang;
mod lamplit;
mod layout;
mod leaf;
mod lettering;
mod lines;
mod masks;
pub mod merak;
pub mod mesh;
mod monument;
mod notebook;
mod papers;
mod park;
mod parts;
pub mod pawnshop;
mod plot;
pub mod police;
mod props;
mod quarry;
mod rack;
mod rental;
mod roof;
mod rooms;
mod road_signs;
mod shop;
mod shophouses;
mod signals;
mod signs;
mod site;
mod slipway;
mod statue;
mod store;
mod street;
mod style;
pub mod surfboard;
mod temple;
pub mod toll;
mod trade;
mod underpass;
mod videotron;
mod warung;
mod watch;

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::{BuildingKind, HeightField, Id, Lamp, Network, Pathway, Pool, Scene};

pub use boutique::Brand;
pub use layout::{Lot, Manner, setback, town_at};
pub use leaf::{Door, Hung, Leaf, Make};
pub use lines::{Cable, CableKind, Pole, PoleKind, Service};
pub use mesh::{Corner, Detail, Facts, Firm, Mesh, Plant};
pub use belongings::{certificate, name_tag};
pub use bureau::is_grand;
pub use fights::{Fight, fights};
pub use ghosts::{Ghost, ghosts, ghosts_of};
pub use gig::{DESK, HANDLE, LOUDSPEAKER, POSTER, brush, bucket, coffees, desk, garland, litter, loudspeaker, poster, poster_outline};
pub use notebook::{notebook, notebook_pen};
pub use papers::{CARDS, bright_word, form, form_pen, name_card, pad, ticket};
pub use park::{Piece, PieceKind};
pub use props::{Dye, Placed, Prop, Shape};
pub use signals::Post;
pub use videotron::{SIZE as SCREEN, Screen, Stand};
pub use watch::watch;
pub use road_signs::RoadSign;

use layout::Land;
use mesh::Kit;
use site::Site;

/// Something that belongs into the mesh of a square.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    Lot(u32),
    Pole(u32),
    /// A pole with traffic lights.
    Post(u32),
    RoadSign(u32),
    /// A screen that shows adverts.
    Screen(u32),
    /// Offerings beside a road.
    Offering(u32),
    Piece(u32),
    /// A piece of the underpass at Simpang Tugu Ngurah Rai.
    Underpass(u32),
    /// A piece of a place on a lot that is too large to be built as one.
    Site(u32, u32),
    /// Something on a beach.
    Camp(u32),
}

/// A square of the world, and what stands in it.
#[derive(Clone, Debug, Default)]
pub struct Square {
    things: Vec<Thing>,
    /// A box around all of it.
    pub low: Vec3,
    pub high: Vec3,
}

/// How much traffic there is in a town.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crowd {
    pub middle: Vec2,
    pub reach: f32,
    /// How many times as much as elsewhere.
    pub times: f32,
}

impl Crowd {
    /// The towns of a scene where it is another than elsewhere.
    pub fn all(scene: &Scene) -> Vec<Self> {
        let towns = scene.towns.iter().filter(|it| it.visible && it.traffic != 1.0);
        towns.map(|it| Self { middle: it.centre, reach: it.radius, times: it.traffic }).collect()
    }
}

/// Everything that was built in a scene.
#[derive(Clone, Debug, Default)]
pub struct Settled {
    pub lots: Vec<Lot>,
    /// What is known about the building on each lot.
    pub facts: Vec<Facts>,
    pub poles: Vec<Pole>,
    pub cables: Vec<Cable>,
    /// The poles with traffic lights.
    pub posts: Vec<Post>,
    pub road_signs: Vec<RoadSign>,
    /// The large screens with adverts.
    pub screens: Vec<Screen>,
    offerings: Vec<canang::Offering>,
    /// Benches, lamps and pavilions in parks.
    pub pieces: Vec<Piece>,
    /// What stands on the beaches.
    pub camps: Vec<beach::Camp>,
    /// What grows on boulevards, beside roads and in parks.
    pub green: Vec<Plant>,
    /// The narrow ways that lead to the houses.
    pub paths: Vec<Pathway>,
    /// The roads of the scene together with those.
    pub roads: Arc<Network>,
    /// Everything that shines on its surroundings at night.
    pub lamps: Vec<Lamp>,
    crossing: Option<underpass::Crossing>,
    /// How many buildings each town has.
    pub counts: HashMap<Id, u32>,
    /// The towns with more traffic than elsewhere, or less.
    pub crowds: Vec<Crowd>,
    /// The ground, levelled for the lots of the towns.
    ground: Option<HeightField>,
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

    /// Settles the towns of a scene on its finished ground, and levels that for them: see [`Settled::ground`].
    pub fn new(scene: &Scene, network: &Network, heights: &HeightField, pools: &[Pool]) -> Self {
        // It may have been levelled for them before.
        let natural = &heights.natural();
        let heights = natural;
        let wanted = scene.towns.iter().any(|it| it.visible) || !scene.buildings.is_empty();
        let lined = network.ways.iter().any(|it| it.lines != studio_core::Lines::None);
        let mut green = green::boulevards(network);
        if !wanted && !lined && network.signals.is_empty() && network.ways.is_empty() {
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
        let mut taken = layout::lots(scene, &land);
        let ground = grading::level(scene, &land, &mut taken.lots, scene.buildings.len(), &mut taken.paths);
        let heights = &ground;
        let land = Land { heights, ..land };
        let facts = facts(&taken.lots);
        let mut paths = taken.paths.clone();
        paths.extend(alleys::spurs(&land, &taken.paths, &taken.lots, &facts));
        paths.extend(alleys::driveways(&land, &taken.lots, &facts));
        paths.extend(cliff_temple::paths(&taken.lots));
        let roads = network.with_paths(&paths);
        let posts = signals::posts(&roads, heights, &facts);
        let road_signs = road_signs::signs(&roads, heights, &facts);
        let mut offerings = canang::at_roads(network, heights);
        green.extend(signals::garden(&posts));
        let mut made = lines::lines(scene, &land, &roads, &taken, &facts, &posts);
        if let Some(club) = taken.lots.iter().find(|it| it.kind == BuildingKind::Merak) {
            // Nothing hangs in front of its tail: there they run below the ground.
            made.cables.retain(|it| it.serves.is_some() || !merak::is_before(club, it.from, it.to));
        }
        made.cables.extend(posts.iter().flat_map(Post::ropes));
        made.cables.extend(taken.lots.iter().filter(|it| it.kind == BuildingKind::Harbour).flat_map(harbour::cables));
        green.extend(green::weeds(&roads, heights));
        green.extend(green::street_trees(network, &roads, heights, &made.poles, &posts, &taken.lots, &facts));
        let (pieces, trees) = park::furnish(&taken.lots, network, heights);
        green.extend(trees);
        green.extend(merak::horizon(&taken.lots, network, heights));
        let around = videotron::Around {
            towns: &scene.towns,
            roads: &scene.roads,
            lots: &taken.lots,
            facts: &facts,
            poles: &made.poles,
            posts: &posts,
            signs: &road_signs,
            cables: &made.cables,
        };
        let screens = videotron::places(&roads, heights, &around);
        made.cables.retain(|it| !screens.iter().any(|place| place.screen.meets(it)));
        green.retain(|it| !screens.iter().any(|place| place.is_behind(it)));
        green.extend(screens.iter().flat_map(|place| place.screen.garden()));
        offerings.retain(|it| screens.iter().all(|place| place.screen.away(vec2(it.foot.x, it.foot.z)) > 0.5));
        let crossing = underpass::Crossing::find(scene, network, heights);
        if let Some(crossing) = &crossing {
            green.extend(crossing.trees(network, heights));
        }
        let camps = beach::settle(heights, scene.sea, &roads, &scene.towns, &taken.lots, &green);
        let mut settled = Self {
            lots: taken.lots,
            facts,
            poles: made.poles,
            cables: made.cables,
            posts,
            road_signs,
            screens: screens.into_iter().map(|it| it.screen).collect(),
            offerings,
            pieces,
            camps,
            green,
            paths,
            crossing,
            roads: Arc::new(roads),
            lamps: Vec::new(),
            counts: HashMap::new(),
            crowds: Crowd::all(scene),
            ground: None,
            squares: Default::default(),
        };
        settled.sort();
        settled.ground = Some(ground);
        settled
    }

    /// The ground as it lies once it is levelled for the towns, unless there are none.
    pub fn levelled(&self) -> Option<&HeightField> {
        self.ground.as_ref()
    }

    /// The same ground, which everybody walks and drives on. `heights` is the one that they were settled on.
    pub fn ground(&self, heights: &HeightField) -> HeightField {
        self.levelled().filter(|it| it.origin() == heights.origin()).unwrap_or(heights).clone()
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

    /// The lamps of everything that stands there. They are the same at every level of detail.
    fn light_up(&mut self) {
        let mut mesh = Mesh::default();
        for pole in &self.poles {
            raise(&mut mesh, Detail::Distant, pole);
        }
        for piece in &self.pieces {
            Kit::new(&mut mesh, Detail::Distant, piece.foot, -piece.ahead).furniture(piece);
        }
        for camp in &self.camps {
            Kit::new(&mut mesh, Detail::Distant, camp.foot, camp.inland).camp(camp);
        }
        for screen in &self.screens {
            Kit::new(&mut mesh, Detail::Distant, screen.foot, screen.ahead).videotron(&screen.stand);
        }
        if let Some(crossing) = &self.crossing {
            for piece in 0..crossing.pieces() {
                crossing.draw(&mut mesh, Detail::Distant, piece, &self.roads);
            }
        }
        self.lamps = mesh.lamps;
        self.lamps.extend(self.facts.iter().flat_map(|it| &it.lamps));
    }

    fn sort(&mut self) {
        self.light_up();
        self.counts.clear();
        for lot in &self.lots {
            *self.counts.entry(lot.owner).or_default() += 1;
        }
        let mut all: Vec<(Vec2, Thing, Vec3, Vec3)> = Vec::new();
        for (index, (lot, facts)) in self.lots.iter().zip(&self.facts).enumerate() {
            if let Some(site) = Site::of(lot.kind) {
                for piece in 0..site.pieces.len() {
                    let (low, high) = site.bounds(lot, piece);
                    let middle = 0.5 * vec2(low.x + high.x, low.z + high.z);
                    all.push((middle, Thing::Site(index as u32, piece as u32), low, high));
                }
                continue;
            }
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
        if let Some(crossing) = &self.crossing {
            for piece in 0..crossing.pieces() {
                let (middle, low, high) = crossing.bounds(&self.roads, piece);
                all.push((middle, Thing::Underpass(piece as u32), low, high));
            }
            // Nothing grows in the cut, nor on the banks above its walls.
            self.green.retain(|plant| !crossing.covers(&self.roads, vec2(plant.place.x, plant.place.z)));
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
        for (index, post) in self.posts.iter().enumerate() {
            let reach = post.arm() + 1.0;
            all.push((
                vec2(post.foot.x, post.foot.z),
                Thing::Post(index as u32),
                post.foot - vec3(reach, 0.5, reach),
                post.foot + vec3(reach, post.tall() + 0.5, reach),
            ));
        }
        for (index, sign) in self.road_signs.iter().enumerate() {
            let p = sign.foot;
            all.push((vec2(p.x, p.z), Thing::RoadSign(index as u32), p - vec3(0.6, 0.5, 0.6), p + vec3(0.6, 2.8, 0.6)));
        }
        for (index, screen) in self.screens.iter().enumerate() {
            let (low, high) = screen.bounds();
            all.push((vec2(screen.foot.x, screen.foot.z), Thing::Screen(index as u32), low, high));
        }
        for (index, offering) in self.offerings.iter().enumerate() {
            let p = offering.foot;
            all.push((vec2(p.x, p.z), Thing::Offering(index as u32), p - vec3(0.5, 0.2, 0.5), p + vec3(0.5, 0.3, 0.5)));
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
        for (index, camp) in self.camps.iter().enumerate() {
            let size = camp.kind.size();
            let reach = size.x.max(size.z) + 0.9;
            all.push((
                vec2(camp.foot.x, camp.foot.z),
                Thing::Camp(index as u32),
                camp.foot - vec3(reach, 0.6, reach),
                camp.foot + vec3(reach, size.y, reach),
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
        self.lots.is_empty() && self.poles.is_empty() && self.posts.is_empty() && self.road_signs.is_empty() && self.camps.is_empty()
    }

    pub fn squares(&self, detail: Detail) -> &HashMap<(i32, i32), Square> {
        &self.squares[detail as usize]
    }

    /// Builds everything in a square, as finely as asked.
    pub fn mesh(&self, detail: Detail, square: (i32, i32)) -> Mesh {
        self.mesh_of(detail, square, |_| true)
    }

    /// The same without the buildings: what stands along the streets and on beaches.
    pub fn mesh_outside(&self, detail: Detail, square: (i32, i32)) -> Mesh {
        self.mesh_of(detail, square, |it| !matches!(it, Thing::Lot(_) | Thing::Site(..)))
    }

    fn mesh_of(&self, detail: Detail, square: (i32, i32), wanted: impl Fn(&Thing) -> bool) -> Mesh {
        let mut mesh = Mesh::default();
        if let Some(square) = self.squares(detail).get(&square) {
            for thing in square.things.iter().filter(|it| wanted(it)) {
                match *thing {
                    Thing::Lot(index) => {
                        let first = mesh.leaves.len();
                        build(&mut mesh, detail, &self.lots[index as usize]);
                        for (number, leaf) in (0..).zip(&mut mesh.leaves[first..]) {
                            (leaf.lot, leaf.number) = (index, number);
                        }
                    }
                    Thing::Pole(index) => raise(&mut mesh, detail, &self.poles[index as usize]),
                    Thing::Post(index) => {
                        let post = &self.posts[index as usize];
                        Kit::new(&mut mesh, detail, post.foot, post.ahead).signal_post(post);
                    }
                    Thing::RoadSign(index) => {
                        let sign = &self.road_signs[index as usize];
                        Kit::new(&mut mesh, detail, sign.foot, sign.ahead).road_sign(sign);
                    }
                    Thing::Screen(index) => {
                        let screen = &self.screens[index as usize];
                        Kit::new(&mut mesh, detail, screen.foot, screen.ahead).videotron(&screen.stand);
                    }
                    Thing::Offering(index) => {
                        let it = &self.offerings[index as usize];
                        Kit::new(&mut mesh, detail, it.foot, it.ahead).canang(Vec3::ZERO, it.count, &dice::Dice::new(it.seed));
                    }
                    Thing::Underpass(piece) => {
                        let crossing = self.crossing.as_ref().expect("it has pieces");
                        crossing.draw(&mut mesh, detail, piece as usize, &self.roads);
                    }
                    Thing::Site(index, piece) => {
                        let (lot, first) = (&self.lots[index as usize], mesh.leaves.len());
                        let site = Site::of(lot.kind).expect("it has pieces");
                        let told = mesh.facts.leaves.len();
                        site.draw(&mut mesh, detail, lot, piece as usize);
                        // Its doors are numbered through all of its pieces.
                        let all = &self.facts[index as usize].leaves;
                        for (leaf, drawn) in mesh.facts.leaves[told..].iter().zip(&mut mesh.leaves[first..]) {
                            let number = all.iter().position(|it| it == leaf).expect("it has the same doors everywhere");
                            (drawn.lot, drawn.number) = (index, number as u32);
                        }
                    }
                    Thing::Piece(index) => {
                        let piece = &self.pieces[index as usize];
                        Kit::new(&mut mesh, detail, piece.foot, -piece.ahead).furniture(piece);
                    }
                    Thing::Camp(index) => {
                        let camp = &self.camps[index as usize];
                        Kit::new(&mut mesh, detail, camp.foot, camp.inland).camp(camp);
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
        // Rice grows right up to a bank between its fields.
        let built = built.into_iter().filter(|it| it.kind != BuildingKind::FieldBank);
        for lot in built.chain(parks) {
            let corners = lot.corners();
            let reach = Self::FURTHEST + if lot.kind == BuildingKind::CliffTemple { cliff_temple::VIEW } else { 0.0 };
            let low = corners.into_iter().fold(Vec2::MAX, Vec2::min) - reach;
            let high = corners.into_iter().fold(Vec2::MIN, Vec2::max) + reach;
            let cell = |metres: f32| ((metres - corner) / spacing).floor().clamp(0.0, side as f32 - 1.0) as usize;
            for z in cell(low.y)..=cell(high.y) {
                for x in cell(low.x)..=cell(high.x) {
                    let place = (vec2(x as f32, z as f32) + 0.5) * spacing + corner;
                    let distance = match lot.kind {
                        BuildingKind::Airport => airport::distance(lot, place),
                        _ => Site::of(lot.kind).map_or_else(|| lot.distance(place), |it| (it.distance)(lot, place)),
                    };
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
                        if lot.kind == BuildingKind::Airport || lot.kind == BuildingKind::CliffTemple && cliff_temple::is_lawn(place) {
                            *here = [byte, Self::LAWN];
                            continue;
                        }
                        *here = [byte, (lot.manner.urban * f32::from(u8::MAX - Self::LAWN)) as u8];
                    }
                }
            }
        }
        // The posts of the police below the screens stand between the lots.
        for screen in self.screens.iter().filter(|it| it.stand != Stand::Post) {
            let cell = |metres: f32| ((metres - corner) / spacing).floor().clamp(0.0, side as f32 - 1.0) as usize;
            let (low, high) = screen.bounds();
            for z in cell(low.z - Self::FURTHEST)..=cell(high.z + Self::FURTHEST) {
                for x in cell(low.x - Self::FURTHEST)..=cell(high.x + Self::FURTHEST) {
                    let place = (vec2(x as f32, z as f32) + 0.5) * spacing + corner;
                    let share = (screen.away(place) - Self::NEAREST) / (Self::FURTHEST - Self::NEAREST);
                    let byte = (share.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let here = &mut map[z * side + x];
                    if byte < here[0] {
                        *here = [byte, here[1].max((0.35 * f32::from(u8::MAX - Self::LAWN)) as u8)];
                    }
                }
            }
        }
        // Nothing wild grows in the cut of the underpass, nor on its banks.
        if let Some(crossing) = &self.crossing {
            let cell = |metres: f32| ((metres - corner) / spacing).floor().clamp(0.0, side as f32 - 1.0) as usize;
            for piece in 0..crossing.pieces() {
                let (_, low, high) = crossing.bounds(&self.roads, piece);
                for z in cell(low.z)..=cell(high.z) {
                    for x in cell(low.x)..=cell(high.x) {
                        let place = (vec2(x as f32, z as f32) + 0.5) * spacing + corner;
                        if crossing.covers(&self.roads, place) {
                            map[z * side + x] = [0, Self::LAWN];
                        }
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
                        mesh.firm.clear();
                        mesh.panes.clear();
                        mesh.leaves.clear();
                        mesh.props.clear();
                        build(&mut mesh, Detail::Distant, lot);
                        let heights = mesh.corners.iter().map(|it| it.position[1]);
                        mesh.facts.top = heights.fold(lot.level + 1.0, f32::max);
                        mesh.facts.lamps = std::mem::take(&mut mesh.lamps);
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
        BuildingKind::House => houses::house(&mut kit, lot),
        BuildingKind::Villa => home::villa(&mut kit, lot),
        BuildingKind::Cottage => houses::cottage(&mut kit, lot),
        BuildingKind::Shophouses => shophouses::shophouses(&mut kit, lot),
        BuildingKind::Warung => warung::warung(&mut kit, lot),
        BuildingKind::MiniMart | BuildingKind::GasStation => store::mini_mart(&mut kit, lot),
        BuildingKind::Guesthouse => shop::guesthouse(&mut kit, lot),
        BuildingKind::Office if bureau::is_grand(lot) => bureau::bureau(&mut kit, lot),
        BuildingKind::Office => shop::office(&mut kit, lot),
        BuildingKind::Cafe => cafe::cafe(&mut kit, lot),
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
        BuildingKind::Parking => airport::parking(&mut kit, lot),
        BuildingKind::Airport => airport::airport(&mut kit, lot),
        BuildingKind::Statue => statue::statue(&mut kit, lot),
        BuildingKind::Quarry => quarry::quarry(&mut kit, lot),
        BuildingKind::NightClub => club::club(&mut kit),
        BuildingKind::Merak => merak::merak(&mut kit, lot),
        BuildingKind::FieldBank => merak::field_bank(&mut kit, lot),
        BuildingKind::Rental => rental::rental(&mut kit, lot),
        BuildingKind::PickUp => rental::pick_up(&mut kit, lot),
        BuildingKind::Komang => komang::komang(&mut kit, lot),
        BuildingKind::Cinema => cinema::cinema(&mut kit, lot),
        BuildingKind::Pawnshop => pawnshop::pawnshop(&mut kit, lot),
        BuildingKind::Slipway => slipway::slipway(&mut kit, lot),
        BuildingKind::ClothesShop => boutique::boutique(&mut kit, lot),
        BuildingKind::FastFood => store::restaurant(&mut kit, lot),
        BuildingKind::FleaMarket => fleamarket::flea_market(&mut kit, lot),
        BuildingKind::Harbour | BuildingKind::CliffTemple => {
            if let Some(site) = Site::of(lot.kind) {
                site.build(&mut kit);
            }
        }
    }
}

fn raise(mesh: &mut Mesh, detail: Detail, pole: &Pole) {
    mesh.lamps.extend(pole.light());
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
            let points = places.map(|(x, z)| RoadPoint { place: vec2(x, z), height: 10.0, bridge: false, tunnel: false });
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
        // The ropes of traffic lights serve nobody.
        let ropes = 2 * bare.posts.len();
        assert!(bare.poles.is_empty() && bare.cables.len() == ropes && !bare.lots.is_empty());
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

    #[test]
    fn traffic_lights_stand_before_the_crossing_and_in_nobodys_way() {
        let (mut scene, ground) = town(0.8);
        (scene.roads[0].width, scene.roads[0].median) = (16.6, 2.4);
        scene.roads[1].width = 14.0;
        let network = Network::of(&scene);
        let built = settled(&scene, &ground);
        assert_eq!(built.posts.len(), 4);
        assert_eq!(built.posts.iter().filter(|it| it.island).count(), 2);
        let flat = |at: Vec3| vec2(at.x, at.z);
        for post in &built.posts {
            let place = flat(post.foot);
            // The crossing begins eight metres before the junction, whose edge is as
            // far from its middle as the other road is wide.
            let half = if post.ahead.x.abs() > 0.5 { 7.0 } else { 8.3 };
            let before = -place.dot(post.ahead) - half;
            assert!((8.4..12.0).contains(&before), "{before}");
            let near = network.at(place).expect("it stands close to its road");
            assert_eq!(near.edge < 0.0, post.island, "{near:?}");
            if post.island {
                assert!(near.across.abs() < 0.01 && post.warrior().is_some());
            } else {
                // On the left side as one drives there, beside the road and beside every path.
                assert!(studio_core::right_of(post.ahead).dot(place) < 0.0);
                assert!(built.roads.at(place).is_none_or(|near| near.edge > 0.3));
                assert!(built.lots.iter().all(|lot| lot.distance(place) > 0.0), "{place}");
            }
            assert!(built.poles.iter().all(|it| flat(it.foot).distance(place) > 1.5));
            let trees = built.green.iter().filter(|it| ["slim_tree", "round_tree", "flame_tree"].contains(&it.asset));
            assert!(trees.filter(|it| flat(it.place).distance(place) < 5.0).count() == 0);
        }
    }

    /// Whoever drives up to them sees all three lamps from far away: red on the left of
    /// those over the road, and at the top of those on the pole.
    #[test]
    fn traffic_lights_have_their_lamps_in_order_at_every_distance() {
        let (mut scene, ground) = town(0.0);
        for road in &mut scene.roads {
            road.width = 14.0;
        }
        let built = settled(&scene, &ground);
        for post in &built.posts {
            let mut last = usize::MAX;
            for detail in Detail::ALL {
                let mut mesh = Mesh::default();
                Kit::new(&mut mesh, detail, post.foot, post.ahead).signal_post(post);
                assert!(mesh.triangles() <= last);
                last = mesh.triangles();
                if detail == Detail::Distant {
                    assert!(mesh.is_empty());
                    continue;
                }
                // Where a lamp is, as metres to the right and up: over the road, or on the pole.
                let lamp = |number: u8, over: bool| {
                    let its = mesh.corners.iter().filter(|it| {
                        let own = (f32::from(it.tint[3]) / 255.0 * 8.0).round() as u8;
                        it.look[0] == mesh::look::SIGNAL && own == number && (it.position[1] - post.foot.y > 5.0) == over
                    });
                    let places: Vec<Vec2> = its
                        .map(|it| {
                            let timing = post.timing;
                            assert_eq!(it.look[1..], [timing.cycle, timing.start, timing.green]);
                            let away = Vec3::from(it.position) - post.foot;
                            vec2(studio_core::right_of(post.ahead).dot(vec2(away.x, away.z)), away.y)
                        })
                        .collect();
                    assert!(!places.is_empty(), "{detail:?}: lamp {number}");
                    places.iter().sum::<Vec2>() / places.len() as f32
                };
                let [red, yellow, green] = [0, 1, 2].map(|it| lamp(it, true));
                assert!(red.x < yellow.x && yellow.x < green.x && (red.y - green.y).abs() < 0.05, "{detail:?}");
                let [red, yellow, green] = [0, 1, 2].map(|it| lamp(it, false));
                assert!(red.y > yellow.y && yellow.y > green.y, "{detail:?}");
                assert!(lamp(3, false).y > lamp(4, false).y, "{detail:?}");
            }
        }
    }

    /// A piece of land for a kind of building. No two seeds have the same.
    pub(crate) fn some_lot(kind: BuildingKind, seed: u32) -> Lot {
        let step = (seed % 12) as f32;
        let size = (kind.size() * vec2(0.8 + 0.05 * step, 1.2 - 0.04 * step)).clamp(kind.smallest(), kind.largest());
        Lot {
            owner: Id::default(),
            kind,
            seed,
            front: vec2(100.0, 50.0),
            into: Vec2::from_angle(seed as f32),
            width: size.x,
            depth: size.y,
            level: 10.4,
            low: 10.0,
            street: 10.1,
            tilt: [0.0, 0.03, -0.02][seed as usize % 3],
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

    /// What people walk around in the streets comes from the buildings as they look from afar.
    /// So whatever stands in their way has to be known there, although nobody draws it.
    #[test]
    fn what_stands_in_the_way_stops_people_although_it_is_not_drawn_from_afar() {
        let mut missing = std::collections::BTreeMap::new();
        for kind in BuildingKind::ALL {
            for seed in 0..40 {
                let lot = some_lot(kind, seed);
                let built = |detail| {
                    let mut mesh = Mesh::default();
                    build(&mut mesh, detail, &lot);
                    mesh
                };
                let (near, far) = (built(Detail::Near), built(Detail::Far));
                // The tyres of the harbour hang on its walls above the water, where nobody walks.
                for placed in near.props.iter().filter(|it| (kind, it.prop) != (BuildingKind::Harbour, Prop::Tyre)) {
                    for &[low, high] in &placed.prop.shape().firm {
                        let middle = placed.now.transform_point3(0.5 * (low + high));
                        let known = far.firm.iter().any(|it| {
                            let (low, high) = (it.places.into_iter().fold(Vec3::MAX, Vec3::min), it.places.into_iter().fold(Vec3::MIN, Vec3::max));
                            (middle - low + 0.1).min(high + 0.1 - middle).min_element() > 0.0
                        });
                        if !known && high.y - low.y > 0.35 {
                            let foot = placed.now.transform_point3(Vec3::ZERO).y - lot.level;
                            *missing.entry(format!("{kind:?} {:?} {:.1} m high, {foot:.1} m up", placed.prop, high.y - low.y)).or_insert(0) += 1;
                        }
                    }
                }
            }
        }
        for (what, count) in &missing {
            println!("{count:4} times {what}");
        }
        assert!(missing.is_empty(), "{} kinds of things stop nobody", missing.len());
    }

    /// What shines is taken from the coarsest building, whichever one is drawn.
    #[test]
    fn buildings_have_the_same_lamps_at_every_distance() {
        for kind in BuildingKind::ALL {
            for seed in 0..12 {
                let lot = some_lot(kind, seed);
                let lamps = |detail| {
                    let mut mesh = Mesh::default();
                    build(&mut mesh, detail, &lot);
                    mesh.lamps
                };
                let all = lamps(Detail::Distant);
                for detail in [Detail::Near, Detail::Middle, Detail::Far] {
                    assert_eq!(lamps(detail), all, "{kind:?} {seed} {detail:?}");
                }
                assert!(all.iter().all(|it| it.reach >= 0.0 && it.colour.min_element() >= 0.0), "{kind:?} {seed}");
            }
        }
    }

    /// Where two faces lie in the same place, now one of them is drawn and now the other, and the building flickers.
    /// The example `flicker` says where, for the lots of the island.
    #[test]
    fn no_building_has_two_faces_in_the_same_place() {
        let mut problems = Vec::new();
        std::thread::scope(|scope| {
            let check = |kinds: &'static [BuildingKind]| {
                scope.spawn(move || {
                    let mut found = Vec::new();
                    for (&kind, seed) in kinds.iter().flat_map(|kind| (0..3).map(move |seed| (kind, seed))) {
                        for detail in [Detail::Near, Detail::Middle] {
                            let all = fights(&some_lot(kind, seed), detail);
                            let area: f32 = all.iter().map(|it| it.area).sum();
                            // Small ones that hardly anybody can get close to are left alone.
                            if area > 0.6 {
                                let first = &all[0];
                                found.push(format!("{kind:?} {seed}, {detail:?}: {area:.2} m², such as {:.2} m² at {:.2} of {:?}", first.area, first.place, first.paints));
                            }
                        }
                    }
                    found
                })
            };
            let kinds: &'static [BuildingKind] = &BuildingKind::ALL;
            let all: Vec<_> = kinds.chunks(10).map(check).collect();
            problems.extend(all.into_iter().flat_map(|it| it.join().expect("the check ends")));
        });
        assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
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
