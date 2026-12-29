//! What there is to stand on and to bump into around the player: the ground in
//! tiles, kerbs, pavements and bridges, houses, poles and trees. Physics touches
//! what is drawn: the ground follows the smooth curve that the renderer draws up
//! close, sampled every half metre, and houses collide with the meshes that the
//! renderer draws from further away. All of it comes and goes on worker threads
//! as the player moves.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use glam::{Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::parry::shape::{HeightField as Field, HeightFieldCellStatus, HeightFieldFlags};
use rapier3d::parry::utils::Array2;
use rapier3d::prelude::*;
use studio_core::structures::{Structures, TUNNEL_CLEARANCE, TUNNEL_WALL, TUNNEL_MOUTH, pool_level, river_speed};
use studio_core::{HeightField, Network, Pool, Swell};
use studio_town::{Detail, Mesh, Settled};

use crate::felled::{Felled, Small, small};
use crate::math::{pose, to_physics};

/// Side of a tile of ground, and how far apart its heights are, in metres.
pub const TILE: f32 = 128.0;
const SPACING: f32 = 0.5;
/// What lies closer than this to the player is made, and what lies further
/// than `KEEP` is let go.
const WANT: f32 = 150.0;
const KEEP: f32 = 280.0;
/// Houses come in the squares that the renderer draws from further away.
const SQUARES: Detail = Detail::Far;
/// Tires on asphalt, shoes on stone.
const FRICTION: f32 = 0.9;
/// Hands that make tiles, houses and kerbs beside the drawing.
const WORKERS: usize = 2;

/// The world as the physics sees it. Nothing here changes while playing.
pub struct Land {
    pub heights: Arc<HeightField>,
    /// With the paths between houses, as they are drawn.
    pub roads: Arc<Network>,
    pub settled: Arc<Settled>,
    pub sea: Option<f32>,
    pub pools: Vec<Pool>,
    /// The waves of the sea.
    pub swell: Swell,
}

impl Land {
    pub fn ground(&self, place: Vec2) -> f32 {
        self.heights.height(place.x, place.y)
    }

    /// How high the water stands at a place, if there is any above the ground.
    pub fn water(&self, place: Vec2) -> Option<f32> {
        let ground = self.ground(place);
        let mut level: Option<f32> = None;
        let mut raise = |height: f32| {
            if height > ground {
                level = Some(level.map_or(height, |it| it.max(height)));
            }
        };
        if let Some(sea) = self.sea {
            raise(sea);
        }
        for pool in self.pools.iter().filter(|pool| pool.covers(place)) {
            raise(pool.surface);
        }
        for fall in &self.roads.falls {
            let foot = Vec2::from(fall.lip) + Vec2::from(fall.ahead) * (fall.reach + 0.45 * fall.pool);
            if place.distance(foot) < fall.pool {
                raise(pool_level(fall));
            }
        }
        if let Some((height, inside)) = self.roads.river_at(place)
            && inside > 0.0
        {
            raise(height);
        }
        level
    }

    /// The same for somebody at a place, who may also be in a tunnel below it.
    pub fn water_around(&self, place: Vec3) -> Option<f32> {
        const ROOF: f32 = 1.5;
        let at = vec2(place.x, place.z);
        self.water(at).filter(|_| place.y > self.ground(at) - ROOF)
    }

    /// Which way the water flows at a place, in metres a second. Slower beside the
    /// banks, and not at all in lakes and in the sea.
    pub fn current(&self, place: Vec2) -> Vec2 {
        let Some((at, inside)) = self.roads.stream_at(place) else { return Vec2::ZERO };
        at.ahead * river_speed(at.grade) * (inside / 1.5).clamp(0.0, 1.0)
    }
}

/// A tree or a rock that the GPU grew, as the physics sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Obstacle {
    /// A trunk from its foot along `up`. Palms rustle in their own way, and small trees
    /// give way to a car.
    Trunk { foot: Vec3, up: Vec3, radius: f32, height: f32, palm: bool, small: Option<Small> },
    /// A rock or a log: a box, turned.
    Stone { middle: Vec3, half: Vec3, turn: Quat },
}

/// What each collider is made from, in its user data, for finding faults.
pub mod kind {
    pub const GROUND: u128 = 1;
    pub const ROOF: u128 = 2;
    pub const HOUSES: u128 = 3;
    pub const POST: u128 = 4;
    pub const KERBS: u128 = 5;
    pub const PLANT: u128 = 6;
    /// What has fallen off a car.
    pub const LOOSE: u128 = 7;
    /// The limbs of somebody who has fallen, and the smooth hulls of cars, which only
    /// those limbs touch.
    pub const PEOPLE: u128 = 8;
    /// The trunk of a small tree, which a car knocks over: see felled.rs.
    pub const SAPLING: u128 = 9;
    /// The leaves of doors, which give way to people: see doors.rs.
    pub const DOORS: u128 = 10;
}

/// What stops people. The limbs of those who have been knocked down are only there for the ground and
/// for cars, doors give way, and litter is kicked aside.
pub(crate) fn stops_people(_: ColliderHandle, it: &Collider) -> bool {
    ![kind::PEOPLE, kind::DOORS].contains(&it.user_data) && !is_litter(it)
}

/// Whether that has fallen off something and lies around: see loose.rs.
pub(crate) fn is_litter(it: &Collider) -> bool {
    it.user_data == kind::LOOSE && it.collision_groups().memberships == Group::GROUP_2
}

/// Everything but doors, for whoever is only looking for a way.
pub(crate) fn no_door(_: ColliderHandle, it: &Collider) -> bool {
    it.user_data != kind::DOORS
}

/// Trees and rocks are asked for again once the player is this far from where
/// they were last asked for, and they reach this far around that place.
pub const PLANTS_AGAIN: f32 = 35.0;
pub const PLANTS_REACH: f32 = 90.0;

enum Job {
    Structures,
    Ground((i32, i32)),
    Square((i32, i32)),
    Part(Arc<Structures>, usize),
}

enum Made {
    Structures(Arc<Structures>),
    Ground((i32, i32), Vec<Collider>),
    Square((i32, i32), Vec<Collider>),
    Part(usize, Vec<Collider>),
}

/// A tile, square or part that was asked for, and then made.
enum Slot {
    Asked,
    Held(Vec<ColliderHandle>),
}

/// The physics world, and what comes and goes in it.
pub struct Surroundings {
    pub wetness: f32,
    /// The time of the waves in this step, in seconds.
    pub time: f32,
    pub world: PhysicsWorld,
    pub land: Arc<Land>,
    jobs: Sender<Job>,
    made: Receiver<Made>,
    structures: Option<Arc<Structures>>,
    asked_structures: bool,
    tiles: HashMap<(i32, i32), Slot>,
    squares: HashMap<(i32, i32), Slot>,
    parts: HashMap<usize, Slot>,
    /// Where the trees and rocks were asked for, and their colliders.
    plants: Option<(Vec2, Vec<ColliderHandle>)>,
    /// The small trees that somebody has knocked over.
    pub felled: Felled,
}

impl Surroundings {
    pub fn new(land: Arc<Land>) -> Self {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (finished, made) = mpsc::channel();
        let inbox = Arc::new(Mutex::new(inbox));
        for _ in 0..WORKERS {
            let (inbox, finished, land) = (inbox.clone(), finished.clone(), land.clone());
            std::thread::spawn(move || {
                loop {
                    // Whoever waits for a job holds the lock; the others wait for it.
                    let job = inbox.lock().map(|it| it.recv());
                    let Ok(Ok(job)) = job else { return };
                    let made = match job {
                        Job::Structures => {
                            let heights: &HeightField = &land.heights;
                            Made::Structures(Arc::new(Structures::new(&land.roads, heights, land.sea)))
                        }
                        Job::Ground(key) => Made::Ground(key, ground_tile(&land, key)),
                        Job::Square(key) => Made::Square(key, square(&land, key)),
                        Job::Part(structures, index) => Made::Part(index, part(&structures, index)),
                    };
                    // Once playing has ended, nobody needs it any more.
                    if finished.send(made).is_err() {
                        return;
                    }
                }
            });
        }
        let mut world = PhysicsWorld::new();
        world.integration_parameters.dt = crate::STEP;
        Self {
            wetness: 0.0,
            time: 0.0,
            world,
            land,
            jobs,
            made,
            structures: None,
            asked_structures: false,
            tiles: HashMap::new(),
            squares: HashMap::new(),
            parts: HashMap::new(),
            plants: None,
            felled: Felled::default(),
        }
    }

    /// Where trees and rocks should be asked for, if they should.
    pub fn plants_wanted(&self, place: Vec3) -> Option<Vec2> {
        let at = vec2(place.x, place.z);
        match &self.plants {
            Some((around, _)) if around.distance(at) < PLANTS_AGAIN => None,
            _ => Some(at),
        }
    }

    /// Replaces the trees and rocks with those that grow around `place`.
    pub fn set_plants(&mut self, place: Vec2, obstacles: &[Obstacle]) {
        if let Some((_, handles)) = self.plants.take() {
            self.remove(handles);
        }
        let colliders = obstacles.iter().map(|it| match *it {
            Obstacle::Trunk { foot, up, small: Some(small), .. } => small.collider(foot, up),
            Obstacle::Trunk { foot, up, radius, height, .. } => upright(foot, foot + up * height, radius),
            Obstacle::Stone { middle, half, turn } => ColliderBuilder::cuboid(half.x, half.y, half.z)
                .position(pose(middle, turn))
                .friction(0.7)
                .user_data(kind::PLANT)
                .collision_groups(firm())
                .build(),
        });
        let handles = self.insert(colliders.collect());
        self.plants = Some((place, handles));
    }

    /// Makes the ground under a place at once, for a start without falling.
    pub fn ground_now(&mut self, place: Vec3) {
        let key = tile_of(place);
        if !matches!(self.tiles.get(&key), Some(Slot::Held(_))) {
            let colliders = ground_tile(&self.land, key);
            self.hold(key, colliders, Kind::Tile);
        }
    }

    /// Asks for what lies around these places, takes in what is finished, and
    /// lets go of what is far from all of them.
    pub fn follow(&mut self, places: &[Vec3]) {
        self.take_in(places);
        if !self.asked_structures {
            self.asked_structures = true;
            let _ = self.jobs.send(Job::Structures);
        }
        let away = |low: Vec2, high: Vec2| {
            places
                .iter()
                .map(|at| {
                    let at = vec2(at.x, at.z);
                    at.distance(at.clamp(low, high))
                })
                .fold(f32::MAX, f32::min)
        };

        // The ground.
        let mut wanted = Vec::new();
        for at in places {
            let (low, high) = (tile_of(*at - WANT), tile_of(*at + WANT));
            for z in low.1..=high.1 {
                for x in low.0..=high.0 {
                    let (from, to) = tile_box((x, z));
                    if away(from, to) < WANT {
                        wanted.push((x, z));
                    }
                }
            }
        }
        for key in wanted {
            if let Entry::Vacant(tile) = self.tiles.entry(key) {
                tile.insert(Slot::Asked);
                let _ = self.jobs.send(Job::Ground(key));
            }
        }

        // Houses, poles and trees.
        let side = Settled::side(SQUARES);
        let keys: Vec<(i32, i32)> = self.land.settled.squares(SQUARES).keys().copied().collect();
        for key in keys {
            let low = vec2(key.0 as f32, key.1 as f32) * side;
            if away(low, low + side) < WANT && !self.squares.contains_key(&key) {
                self.squares.insert(key, Slot::Asked);
                let _ = self.jobs.send(Job::Square(key));
            }
        }

        // Kerbs, pavements and bridges.
        if let Some(structures) = self.structures.clone() {
            for (index, it) in structures.parts.iter().enumerate() {
                let (low, high) = (vec2(it.low.x, it.low.z), vec2(it.high.x, it.high.z));
                if away(low, high) < WANT && !self.parts.contains_key(&index) {
                    self.parts.insert(index, Slot::Asked);
                    let _ = self.jobs.send(Job::Part(structures.clone(), index));
                }
            }
        }

        self.let_go(places);
    }

    /// Whether there is ground below a place right now.
    pub fn carries(&self, place: Vec3) -> bool {
        matches!(self.tiles.get(&tile_of(place)), Some(Slot::Held(_)))
    }

    /// Whether everything close to a place has been made, so that it can stand there.
    pub fn is_ready(&self, place: Vec3) -> bool {
        let held = |slot: Option<&Slot>| matches!(slot, Some(Slot::Held(_)));
        let Some(structures) = &self.structures else { return false };
        let near = |low: Vec2, high: Vec2| {
            let at = vec2(place.x, place.z);
            at.distance(at.clamp(low, high)) < 40.0
        };
        let side = Settled::side(SQUARES);
        let squares = self.land.settled.squares(SQUARES).keys().filter(|key| {
            let low = vec2(key.0 as f32, key.1 as f32) * side;
            near(low, low + side)
        });
        let parts = structures.parts.iter().enumerate().filter(|(_, it)| {
            near(vec2(it.low.x, it.low.z), vec2(it.high.x, it.high.z))
        });
        held(self.tiles.get(&tile_of(place)))
            && squares.into_iter().all(|key| held(self.squares.get(key)))
            && parts.into_iter().all(|(index, _)| held(self.parts.get(&index)))
    }

    fn take_in(&mut self, places: &[Vec3]) {
        while let Ok(made) = self.made.try_recv() {
            match made {
                Made::Structures(structures) => self.structures = Some(structures),
                Made::Ground(key, colliders) => self.hold(key, colliders, Kind::Tile),
                Made::Square(key, colliders) => self.hold(key, colliders, Kind::Square),
                Made::Part(index, colliders) => {
                    if let Some(Slot::Asked) = self.parts.get(&index) {
                        let handles = self.insert(colliders);
                        self.parts.insert(index, Slot::Held(handles));
                    }
                }
            }
        }
        // What arrives too late is let go at once.
        self.let_go(places);
    }

    fn hold(&mut self, key: (i32, i32), colliders: Vec<Collider>, kind: Kind) {
        let slots = match kind {
            Kind::Tile => &self.tiles,
            Kind::Square => &self.squares,
        };
        // Made twice, or let go meanwhile.
        if matches!(slots.get(&key), Some(Slot::Held(_))) {
            return;
        }
        let handles = self.insert(colliders);
        let slots = match kind {
            Kind::Tile => &mut self.tiles,
            Kind::Square => &mut self.squares,
        };
        slots.insert(key, Slot::Held(handles));
    }

    /// Whatever has been knocked over meanwhile does not stand up again.
    fn insert(&mut self, colliders: Vec<Collider>) -> Vec<ColliderHandle> {
        let stand: Vec<Collider> = colliders.into_iter().filter(|it| !self.has_fallen(it)).collect();
        stand.into_iter().map(|it| self.world.insert_collider(it, None)).collect()
    }

    fn let_go(&mut self, places: &[Vec3]) {
        let away = |low: Vec2, high: Vec2| {
            places
                .iter()
                .map(|at| {
                    let at = vec2(at.x, at.z);
                    at.distance(at.clamp(low, high))
                })
                .fold(f32::MAX, f32::min)
        };
        let side = Settled::side(SQUARES);
        let far_tiles: Vec<_> = self
            .tiles
            .keys()
            .filter(|key| {
                let (low, high) = tile_box(**key);
                away(low, high) > KEEP
            })
            .copied()
            .collect();
        for key in far_tiles {
            if let Some(Slot::Held(handles)) = self.tiles.remove(&key) {
                self.remove(handles);
            }
        }
        let far_squares: Vec<_> = self
            .squares
            .keys()
            .filter(|key| {
                let low = vec2(key.0 as f32, key.1 as f32) * side;
                away(low, low + side) > KEEP
            })
            .copied()
            .collect();
        for key in far_squares {
            if let Some(Slot::Held(handles)) = self.squares.remove(&key) {
                self.remove(handles);
            }
        }
        if let Some(structures) = self.structures.clone() {
            let far_parts: Vec<_> = self
                .parts
                .keys()
                .filter(|index| {
                    let it = &structures.parts[**index];
                    away(vec2(it.low.x, it.low.z), vec2(it.high.x, it.high.z)) > KEEP
                })
                .copied()
                .collect();
            for index in far_parts {
                if let Some(Slot::Held(handles)) = self.parts.remove(&index) {
                    self.remove(handles);
                }
            }
        }
    }

    fn remove(&mut self, handles: Vec<ColliderHandle>) {
        for handle in handles {
            self.world.remove_collider(handle);
        }
    }

    /// How many colliders stand in the world, for the measurements.
    pub fn count(&self) -> usize {
        self.world.colliders.len()
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Tile,
    Square,
}

fn tile_of(place: Vec3) -> (i32, i32) {
    ((place.x / TILE).floor() as i32, (place.z / TILE).floor() as i32)
}

/// The corners of a tile, seen from above.
fn tile_box((x, z): (i32, i32)) -> (Vec2, Vec2) {
    let low = vec2(x as f32, z as f32) * TILE;
    (low, low + TILE)
}

/// The ground of a tile, sampled from the curve that the renderer draws. Where
/// a road runs through a tunnel the ground above it is a roof of its own, and
/// before its mouths the ground opens, as it does on screen.
fn ground_tile(land: &Land, key: (i32, i32)) -> Vec<Collider> {
    let samples = (TILE / SPACING) as usize + 1;
    let (low, _) = tile_box(key);
    let place = |row: usize, column: usize| low + vec2(column as f32, row as f32) * SPACING;
    // Rows go south and columns east, and the array keeps its columns together.
    let mut heights = vec![0.0; samples * samples];
    for column in 0..samples {
        for row in 0..samples {
            let at = place(row, column);
            heights[row + column * samples] = land.heights.height(at.x, at.y);
        }
    }
    let mut colliders = Vec::new();
    let tunnels = Tunnels::near(&land.roads, low, low + TILE);
    let mut field = Field::with_flags(
        Array2::new(samples, samples, heights.clone()),
        Vector::new(TILE, 1.0, TILE),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    );
    if !tunnels.is_empty() {
        let mut roof = Vec::new();
        for column in 0..samples - 1 {
            for row in 0..samples - 1 {
                let middle = place(row, column) + 0.5 * SPACING;
                // Before a mouth the ground steps up by the height of the tunnel, so its lowest
                // corner may lie far below the others.
                let corners = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(r, c)| heights[row + r + (column + c) * samples]);
                let lowest = corners.into_iter().fold(f32::MAX, f32::min);
                match tunnels.cut(middle, lowest) {
                    Cut::Keep => {}
                    Cut::Open => field.set_cell_status(row, column, HeightFieldCellStatus::CELL_REMOVED),
                    Cut::Roof => {
                        field.set_cell_status(row, column, HeightFieldCellStatus::CELL_REMOVED);
                        roof.push((row, column));
                    }
                }
            }
        }
        // The ground above a tunnel can be walked on from above and hit from
        // below, which a field of heights can't do.
        if !roof.is_empty() {
            let mut corners = Vec::new();
            let mut triangles = Vec::new();
            for (row, column) in roof {
                let first = corners.len() as u32;
                for (r, c) in [(row, column), (row, column + 1), (row + 1, column + 1), (row + 1, column)] {
                    let at = place(r, c);
                    corners.push(Vector::new(at.x, heights[r + c * samples], at.y));
                }
                triangles.push([first, first + 1, first + 2]);
                triangles.push([first, first + 2, first + 3]);
            }
            colliders.extend(solid(corners, triangles, kind::ROOF));
        }
    }
    let middle = low + 0.5 * TILE;
    colliders.push(
        ColliderBuilder::new(SharedShape::new(field))
            .translation(Vector::new(middle.x, 0.0, middle.y))
            .friction(FRICTION)
            .user_data(kind::GROUND)
            .collision_groups(firm())
            .build(),
    );
    colliders
}

/// What becomes of the ground at a place near a tunnel.
enum Cut {
    Keep,
    /// It stands between the road and the roof: the mouth of the tunnel.
    Open,
    /// It lies on the roof.
    Roof,
}

/// The tunnels near a tile, as lines through their middles.
struct Tunnels {
    lines: Vec<TunnelLine>,
}

struct TunnelLine {
    /// Places along the middle of the road, every metre, with their heights.
    points: Vec<(Vec2, f32)>,
    /// How far from its middle the walls stand.
    wide: f32,
}

impl Tunnels {
    fn near(roads: &Network, low: Vec2, high: Vec2) -> Self {
        let mut lines = Vec::new();
        for way in &roads.ways {
            for tunnel in &way.tunnels {
                let from = (tunnel.start - TUNNEL_MOUTH).max(0.0);
                let to = (tunnel.end + TUNNEL_MOUTH).min(way.course.length);
                let steps = ((to - from) / 1.0).ceil().max(1.0) as usize;
                let points: Vec<(Vec2, f32)> = (0..=steps)
                    .map(|step| {
                        let at = way.course.at(from + (to - from) * step as f32 / steps as f32);
                        (at.place, at.height)
                    })
                    .collect();
                let reach = way.half + TUNNEL_WALL + 1.0;
                let touches = points
                    .iter()
                    .any(|(at, _)| at.cmpge(low - reach).all() && at.cmple(high + reach).all());
                if touches {
                    lines.push(TunnelLine { points, wide: way.half + TUNNEL_WALL });
                }
            }
        }
        Self { lines }
    }

    fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// `lowest` is how low the ground gets around a place. The deck of a tunnel carries the
    /// road from wall to wall and as far before its mouths as the ground opens, so nothing of
    /// the ground is needed there. What is left of it would be a step across the lanes.
    fn cut(&self, place: Vec2, lowest: f32) -> Cut {
        for line in &self.lines {
            // Where the middle of the road is closest: how far that is, along which of its
            // pieces, and how high the road is there.
            let mut closest = (f32::MAX, false, 0.0);
            let last = line.points.len().saturating_sub(2);
            for (index, pair) in line.points.windows(2).enumerate() {
                let ((a, ha), (b, hb)) = (pair[0], pair[1]);
                let along = b - a;
                let share = (place - a).dot(along) / along.length_squared().max(1e-6);
                let held = share.clamp(0.0, 1.0);
                let far = place.distance(a + along * held);
                if far < closest.0 {
                    closest = (far, index == 0 && share < 0.0 || index == last && share > 1.0, ha + (hb - ha) * held);
                }
            }
            // Beyond both ends there is no deck, only the ground.
            let (far, beyond, road) = closest;
            if far < line.wide && !beyond {
                return if lowest > road + TUNNEL_CLEARANCE { Cut::Roof } else { Cut::Open };
            }
        }
        Cut::Keep
    }
}

/// What nobody gets through in a mesh, besides its triangles.
pub fn hulls(mesh: &Mesh) -> impl Iterator<Item = Collider> {
    mesh.firm.iter().filter_map(|body| {
        let places: Vec<Vector> = body.places.iter().map(|&it| to_physics(it)).collect();
        let groups = if body.soft { InteractionGroups::new(FURNITURE, Group::ALL, InteractionTestMode::And) } else { firm() };
        Some(ColliderBuilder::convex_hull(&places)?.friction(FRICTION).user_data(kind::HOUSES).collision_groups(groups).build())
    })
}

/// The houses, temples and monuments of a square as the renderer draws them
/// from further away, and its poles and trees as cylinders.
fn square(land: &Land, key: (i32, i32)) -> Vec<Collider> {
    let settled = &land.settled;
    let mesh = settled.mesh(SQUARES, key);
    let mut colliders = Vec::new();
    if !mesh.indices.is_empty() {
        let corners: Vec<Vector> = mesh.corners.iter().map(|it| to_physics(it.position.into())).collect();
        colliders.extend(solid(corners, mesh.standing().collect(), kind::HOUSES));
    }
    colliders.extend(hulls(&mesh));
    let side = Settled::side(SQUARES);
    let inside = |at: Vec3| {
        let low = vec2(key.0 as f32, key.1 as f32) * side;
        let at = vec2(at.x, at.z);
        at.cmpge(low).all() && at.cmplt(low + side).all()
    };
    for pole in settled.poles.iter().filter(|pole| inside(pole.foot)) {
        let top = pole.foot + vec3(pole.lean.x, pole.tall, pole.lean.y);
        colliders.push(upright(pole.foot, top, 0.14));
    }
    // Those with traffic lights. Whatever hangs on them is too high to run into.
    for post in settled.posts.iter().filter(|post| inside(post.foot)) {
        colliders.push(upright(post.foot, post.foot + Vec3::Y * post.tall(), 0.13));
    }
    for plant in settled.green.iter().filter(|plant| inside(plant.place)) {
        let foot = plant.place - Vec3::Y * 0.3;
        if let Some(small) = small(plant.asset, plant.scale) {
            colliders.push(small.collider(foot, Vec3::Y));
        } else if let Some(radius) = trunk(plant.asset) {
            let scale = plant.scale.clamp(0.4, 1.6);
            colliders.push(upright(foot, foot + Vec3::Y * 3.5 * scale.max(0.8), radius * scale.sqrt()));
        }
    }
    colliders
}

/// How thick the trunk of a planted tree is, or nothing for what one walks through.
fn trunk(asset: &str) -> Option<f32> {
    match asset {
        "coconut_palm" => Some(0.17),
        "frangipani" => Some(0.13),
        "slim_tree" => Some(0.12),
        "round_tree" | "flame_tree" => Some(0.2),
        "banyan" => Some(0.8),
        "mast_tree" => Some(0.14),
        "broadleaf" | "broad_tree" | "rain_tree" => Some(0.35),
        _ => None,
    }
}

/// A round post from its foot to its top.
pub fn upright(foot: Vec3, top: Vec3, radius: f32) -> Collider {
    let along = top - foot;
    let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
    ColliderBuilder::cylinder(0.5 * along.length(), radius)
        .position(pose(foot + 0.5 * along, turn))
        .friction(0.6)
        .user_data(kind::POST)
        .collision_groups(firm())
        .build()
}

/// All that is firm stops everything but the smooth hulls of cars, which are only there for
/// people (`hull_of` in car.rs). Otherwise a hull would catch a blow, and its car would
/// never feel it.
pub fn firm() -> InteractionGroups {
    InteractionGroups::new(Group::GROUP_1, Group::ALL, InteractionTestMode::And)
}

/// Tables, chairs and whatever else stops people, but is not in the way of a camera.
pub const FURNITURE: Group = Group::GROUP_6;

/// A mesh to collide with, without the triangles that have no area or no
/// place: a wheel that met one would take its way for a number that is none.
fn solid(corners: Vec<Vector>, triangles: Vec<[u32; 3]>, what: u128) -> Option<Collider> {
    let kept: Vec<[u32; 3]> = triangles
        .into_iter()
        .filter(|three| {
            let [a, b, c] = three.map(|it| corners[it as usize]);
            let across = (b - a).cross(c - a);
            a.is_finite() && b.is_finite() && c.is_finite() && across.length_squared() > 1e-10
        })
        .collect();
    if kept.is_empty() {
        return None;
    }
    let builder = ColliderBuilder::trimesh(corners, kept).ok()?;
    Some(builder.friction(FRICTION).user_data(what).collision_groups(firm()).build())
}

/// A part of the kerbs, pavements and bridges.
fn part(structures: &Structures, index: usize) -> Vec<Collider> {
    let part = &structures.parts[index];
    let indices = &structures.indices[part.indices.start as usize..part.indices.end as usize];
    let mut remap: HashMap<u32, u32> = HashMap::new();
    let mut corners = Vec::new();
    let mut triangles = Vec::with_capacity(indices.len() / 3);
    for triangle in indices.chunks_exact(3) {
        let three = [0, 1, 2].map(|it| {
            let index = triangle[it];
            *remap.entry(index).or_insert_with(|| {
                corners.push(to_physics(structures.corners[index as usize].position.into()));
                corners.len() as u32 - 1
            })
        });
        triangles.push(three);
    }
    solid(corners, triangles, kind::KERBS).into_iter().collect()
}

#[cfg(test)]
mod tunnel_tests;

#[cfg(test)]
mod store_tests {
    use super::*;
    use crate::{STEP, person::Person};
    use studio_core::{Building, BuildingKind, Scene};

    #[test]
    fn drive_from_the_road_between_the_pumps() {
        use crate::car::{Car, Pedals, tests::run};
        use crate::kinds::Make;
        use studio_core::{Pavement, Road, RoadKind, RoadPoint};

        let mut scene = Scene::new(1024.);
        let mut road = Road::new(RoadKind::Street, vec![
            RoadPoint::new(vec2(5., 30.), 0.),
            RoadPoint::new(vec2(105., 30.), 0.),
        ]);
        road.width = 10.;
        road.pavement = Some(Pavement::Bricks);
        scene.roads.push(road);
        scene.buildings.push(Building::new(BuildingKind::GasStation, vec2(50., 49.95), 0., 1));
        let heights = Arc::new(HeightField::level(1024., 513));
        let roads = Arc::new(Network::of(&scene));
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let structures = Structures::new(&roads, &heights, None);
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        let mut around = Surroundings::new(Arc::new(land));
        let start = vec3(50., 0., 30.);
        around.ground_now(start);
        around.insert(square(&around.land, (0, 0)));
        for index in 0..structures.parts.len() {
            around.insert(part(&structures, index));
        }
        around.world.step();
        let mut car = Car::new(&mut around, &Make::stand_in(), start, std::f32::consts::PI, [0; 3]);
        run(&mut around, &mut car, Pedals::default(), 1.);
        for _ in 0..300 {
            run(&mut around, &mut car, Pedals { throttle: 0.35, ..Pedals::default() }, STEP);
            if car.now.0.z > 43. { break; }
        }
        assert!(car.now.0.z > 43. && (car.now.0.x - 50.).abs() < 1., "car at {:?}", car.now.0);
    }

    #[test]
    fn walk_into_the_store_and_back_out() {
        for kind in [BuildingKind::MiniMart, BuildingKind::GasStation, BuildingKind::ClothesShop] {
            let mut scene = Scene::new(1024.0);
            let building = Building::new(kind, vec2(50., 50.), 0., 1);
            scene.buildings.push(building);
            let heights = Arc::new(HeightField::level(1024.0, 513));
            let roads = Arc::new(Network::default());
            let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
            let register = settled.facts[0].register.unwrap();
            let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
            let mut around = Surroundings::new(Arc::new(land));
            let start = vec3(50., 0.25, register.z - 4.0);
            around.ground_now(start);
            around.insert(square(&around.land, (0, 0)));
            around.world.step();
            let mut player = Person::new(start, 0.);
            for _ in 0..150 {
                player.step(&around, Vec2::Y * 2., false, STEP);
            }
            assert!(player.feet.z > register.z && player.feet.z < register.z + 2.5, "{kind:?} {:?}", player.feet);
            for _ in 0..180 {
                player.step(&around, Vec2::NEG_Y * 2., false, STEP);
            }
            assert!(player.feet.z < start.z + 0.5, "{kind:?} {:?}", player.feet);
        }
    }

    /// From the street through every room of the night club, up its stairs, and out onto
    /// the roof. Places count to the right as seen from the street, and away from it.
    #[test]
    fn walk_through_the_night_club() {
        let mut scene = Scene::new(1024.0);
        scene.buildings.push(Building::new(BuildingKind::NightClub, vec2(64., 64.), 0., 1));
        let heights = Arc::new(HeightField::level(1024.0, 513));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let lot = settled.lots[0];
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        let mut around = Surroundings::new(Arc::new(land));
        let world = |x: f32, z: f32| lot.at(x, z);
        let start = world(0.0, -3.0);
        let start = vec3(start.x, 0.1, start.y);
        around.ground_now(start);
        around.insert(square(&around.land, (0, 0)));
        around.world.step();
        // Where to go, and how high it is there.
        let downstairs = [
            ("gate", 0.0, 1.6, 0.0),
            ("bridge", 0.0, 7.8, 0.75),
            ("terrace", 0.0, 11.0, 0.0),
            ("door of the bar", -3.8, 13.4, 0.0),
            ("bar", -3.8, 16.4, 0.3),
            ("middle of the bar", -5.2, 20.0, 0.3),
            ("arch to the hall", -7.9, 24.8, 0.3),
            ("hall", -7.9, 27.6, 0.3),
            ("dance floor", -3.0, 33.0, 0.3),
            ("arch to the stairs", 5.4, 30.3, 0.3),
            ("stairs", 9.2, 30.3, 0.3),
            ("door of the mirrors", 8.05, 36.4, 0.3),
            ("mirrors", 8.05, 38.4, 0.3),
            ("door of the mirrors", 8.05, 36.4, 0.3),
            ("arch to the lounge", 9.7, 28.0, 0.3),
            ("lounge", 9.7, 23.6, 0.3),
            ("arch to the lounge", 9.7, 28.0, 0.3),
            ("foot of the stairs", 12.45, 27.2, 0.3),
            ("top of the stairs", 12.45, 34.8, 4.7),
        ];
        let upstairs = [
            ("cinema", 10.6, 34.9, 4.7),
            ("behind the seats", 10.4, 28.0, 4.7),
            ("door of the velvet bar", 9.5, 25.0, 4.7),
            ("velvet bar", 5.0, 20.6, 4.7),
            ("door of the roof", 0.8, 20.3, 4.7),
            ("roof", -2.5, 20.3, 4.7),
            ("door of the gallery", -7.0, 24.9, 4.7),
            ("gallery", -7.0, 27.6, 4.7),
            ("end of the gallery", 5.0, 27.7, 4.7),
            ("cinema again", 8.4, 27.7, 4.7),
        ];
        let mut player = Person::new(start, 0.);
        let mut stuck = Vec::new();
        for (name, x, z, high) in downstairs.into_iter().chain(upstairs) {
            let goal = world(x, z);
            let mut left = 14.0;
            while left > 0.0 {
                let way = goal - vec2(player.feet.x, player.feet.z);
                if way.length() < 0.3 {
                    break;
                }
                player.step(&around, way.normalize() * 1.8, false, STEP);
                left -= STEP;
            }
            let at = vec2(player.feet.x, player.feet.z) - vec2(lot.front.x, lot.front.y);
            let own = vec3(at.dot(lot.right()), player.feet.y - lot.level, at.dot(lot.into));
            if left <= 0.0 || (own.y - high).abs() > 0.2 {
                stuck.push(format!("{name}: at {own:.2} instead of ({x}, {high}, {z})"));
                let there = vec3(goal.x, lot.level + high + 0.05, goal.y);
                player = Person::new(there, 0.);
            }
        }
        assert!(stuck.is_empty(), "{}", stuck.join("\n"));
    }

    /// From the gate of the harbour down to the quay, to the ticket window, and out to the end
    /// of the pier, and down the stairs between the terraces as well.
    #[test]
    fn walk_through_the_harbour() {
        use studio_core::harbour::{DECK, LOWER, QUAY, SIZE, TOP, UPPER};
        let mut scene = Scene::new(1024.0);
        scene.buildings.push(Building::new(BuildingKind::Harbour, vec2(0.0, -0.5 * SIZE.y), 180.0, 1));
        let heights = Arc::new(HeightField::level(1024.0, 513));
        let roads = Arc::new(Network::default());
        let settled = Arc::new(Settled::new(&scene, &roads, &heights, &[]));
        let land = Land { heights, roads, settled, sea: None, pools: Vec::new(), swell: Swell::default() };
        let mut around = Surroundings::new(Arc::new(land));
        around.ground_now(vec3(0.0, 0.1, -10.0));
        for x in -1..=0 {
            for z in -2..=0 {
                around.insert(square(&around.land, (x, z)));
            }
        }
        around.world.step();
        // Every way begins at its first place, and says how high it is at the others.
        let ways: [&[(&str, f32, f32, f32)]; 3] = [
            &[
                ("gate", 2.0, 2.0, TOP),
                ("foot of the drive", 2.0, 76.0, QUAY),
                ("quay", -7.0, 110.0, QUAY),
                ("pier", -7.0, 160.0, studio_core::harbour::deck(160.0)),
                ("head of the pier", -7.0, 200.0, DECK),
                ("landing", -7.0, 205.7, 0.42),
                ("head of the pier again", -7.0, 200.0, DECK),
            ],
            &[
                ("forecourt", -20.0, 12.0, TOP),
                ("first stairs", -31.85, 20.0, TOP),
                ("upper terrace", -31.85, 30.0, UPPER),
                ("second stairs", -31.85, 41.0, UPPER),
                ("lower terrace", -31.85, 49.0, LOWER),
                ("third stairs", -31.85, 62.0, LOWER),
                ("yard", -31.85, 70.0, QUAY),
            ],
            &[
                ("quay", -8.0, 92.6, QUAY),
                ("hall", -12.6, 92.6, QUAY + 0.3),
                ("way between the benches", -17.0, 92.6, QUAY + 0.3),
                ("behind them", -17.0, 97.6, QUAY + 0.3),
                ("in front of the windows", -22.0, 97.6, QUAY + 0.3),
                ("ticket window", -24.55, 90.4, QUAY + 0.3),
            ],
        ];
        let world = |x: f32, high: f32, z: f32| vec3(x, high + 0.05, -z);
        let mut stuck = Vec::new();
        for way in ways {
            let (_, x, z, high) = way[0];
            let mut player = Person::new(world(x, high, z), 0.);
            for &(name, x, z, high) in &way[1..] {
                let goal = world(x, high, z);
                let mut left = 70.0;
                while left > 0.0 {
                    let to = vec2(goal.x - player.feet.x, goal.z - player.feet.z);
                    if to.length() < 0.3 {
                        break;
                    }
                    player.step(&around, to.normalize() * 1.8, false, STEP);
                    left -= STEP;
                }
                if left <= 0.0 || (player.feet.y - high).abs() > 0.2 {
                    stuck.push(format!("{name}: at {:.2} instead of {goal:.2}", player.feet));
                    player = Person::new(goal, 0.);
                }
            }
        }
        assert!(stuck.is_empty(), "{}", stuck.join("\n"));
    }
}
