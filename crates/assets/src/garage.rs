//! Turns models of cars that others have made into cars for the game. Each of them
//! has a recipe: which way it stands in its file, what its pieces are, where doors
//! and lids are cut out of a body that is all of one piece, and which badges and
//! number plates give way to invented ones. Cars that are built alike share one that
//! looks at their pieces: see alike.rs. A scooter and boats are made in the same way:
//! see others.rs. What the police has is made of some of them, and of a model of our own: see
//! police.rs. A helicopter for tourists has the same model: see charter.rs.
//!
//! While a car is worked on, it stands on the road: y is the height above it, z
//! counts ahead and x to the left, in metres. The finished one counts from the middle
//! of its body.

mod alike;
mod charter;
mod drawing;
mod others;
mod police;
mod recipes;
mod signs;

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};

use glam::{Mat3, Quat, Vec2, Vec3, Vec3Swizzles, Vec4, Vec4Swizzles, vec2, vec3};
use serde::{Deserialize, Serialize};

use crate::cars::{Class, Corner, Model, NO_PICTURE, NOTHING, Part, Role, divide, facing, share, stuff};
use crate::coarse::thinner;
use crate::library::{forget, squeeze};
use crate::{Content, Format, Image, Pack, PackWriter, linear, model, srgb};
use recipes::{Other, Recipe};

pub const FILE: &str = "cars.pack";
/// Pixels along each side of a page of pictures.
pub const SIDE: u32 = 2048;
/// Edges longer than this, in metres, could not bend. Those of a car longer than four
/// metres may be longer as well, since it has more of them.
const FINE: f32 = 0.13;
/// The same for what never bends: only so that light and shade have places on it.
const BROAD: f32 = 0.35;
/// A scooter stands as firmly as if it had wheels this far to both sides, in metres.
const TRACK: f32 = 0.30;

/// How large a car is and where its wheels are, in its own frame. A scooter has two of them
/// on each side of the real ones, and those of a boat only say how deep its keel is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Size {
    /// Half the size of its body below the windows, and of the cabin above it.
    pub body: Vec3,
    pub cabin: Vec3,
    pub cabin_at: Vec3,
    /// The middles of its wheels while it stands, front left first. Smaller ones are lower.
    pub wheels: [Vec3; 4],
    /// Of the largest of them.
    pub wheel_radius: f32,
    pub wheel_width: f32,
    #[serde(default)]
    pub class: Class,
    /// Where whoever rides it has their hips, and the middle between their feet. A car only
    /// says how high the floor below their feet is: the rest follows from the steering wheel.
    #[serde(default)]
    pub seat: [Vec3; 2],
    /// A place on the axis that the fork of a scooter turns around, and the end of the tiller
    /// of a boat that has one.
    #[serde(default)]
    pub fork: Vec3,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    name: String,
    size: Size,
    parts: Vec<Part>,
    corners: usize,
    indices: usize,
}

#[derive(Serialize, Deserialize)]
struct Index {
    cars: Vec<Entry>,
    /// For each page the blocks with its colours, normals and surfaces.
    pages: Vec<[usize; 3]>,
}

/// The finished cars on disk.
pub struct Garage {
    pack: Pack<Index>,
}

impl Garage {
    pub fn open(path: &Path) -> Result<Self, String> {
        Ok(Self { pack: Pack::open(path)? })
    }

    /// Every car, in the order that the pack has them.
    pub fn cars(&mut self) -> Result<Vec<(Model, Size)>, String> {
        let entries = std::mem::take(&mut self.pack.about.cars);
        let mut cars = Vec::new();
        for it in &entries {
            let whole = |_| format!("{} is damaged in the library", it.name);
            let corners = bytemuck::allocation::try_cast_vec(self.pack.read(it.corners)?);
            let corners = corners.or_else(|(_, bytes)| bytemuck::try_cast_slice(&bytes).map(<[Corner]>::to_vec));
            let indices = self.pack.read(it.indices)?;
            let indices = bytemuck::try_cast_slice::<u8, u32>(&indices).map(<[u32]>::to_vec);
            let model = Model {
                name: it.name.clone(),
                corners: corners.map_err(whole)?,
                indices: indices.map_err(whole)?,
                parts: it.parts.clone(),
            };
            if model.indices.iter().any(|&index| index as usize >= model.corners.len()) {
                return Err(format!("{} is damaged in the library", it.name));
            }
            cars.push((model, it.size));
        }
        self.pack.about.cars = entries;
        Ok(cars)
    }

    pub fn pages(&self) -> usize {
        self.pack.about.pages.len()
    }

    /// The compressed colours, normals and surfaces of a page, with all their levels.
    pub fn page(&mut self, page: usize) -> Result<[Vec<u8>; 3], String> {
        let blocks = *self.pack.about.pages.get(page).ok_or("the library has no such page")?;
        Ok([self.pack.read(blocks[0])?, self.pack.read(blocks[1])?, self.pack.read(blocks[2])?])
    }
}

/// A corner of a triangle while its car is worked on.
#[derive(Clone, Copy, Debug)]
struct Point {
    at: Vec3,
    normal: Vec3,
    uv: Vec2,
}

/// How a surface looks. Its picture is one of the recipe's.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    stuff: u8,
    tint: [u8; 3],
    rough: u8,
    metal: u8,
    picture: Option<usize>,
}

impl Look {
    const fn new(stuff: u8, tint: [u8; 3], rough: u8, metal: u8) -> Self {
        Self { stuff, tint, rough, metal, picture: None }
    }

    const fn plain(tint: [u8; 3], rough: u8) -> Self {
        Self::new(stuff::PLAIN, tint, rough, 0)
    }

    /// With all that a picture says about it.
    const fn from(picture: usize) -> Self {
        Self { stuff: stuff::PLAIN, tint: [255; 3], rough: 255, metal: 255, picture: Some(picture) }
    }

    const fn of(self, stuff: u8) -> Self {
        Self { stuff, ..self }
    }
}

const PAINT: Look = Look::new(stuff::PAINT, [255; 3], 90, 0);
const CHROME: Look = Look::new(stuff::PLAIN, [205, 207, 210], 36, 255);
const ALLOY: Look = Look::new(stuff::PLAIN, [172, 174, 178], 84, 225);
const SATIN: Look = Look::new(stuff::PLAIN, [168, 170, 174], 70, 255);
const STEEL: Look = Look::new(stuff::PLAIN, [118, 120, 124], 125, 220);
const RUBBER: Look = Look::plain([24, 24, 25], 205);
/// Lamps whose picture says which light it is at each place.
const LAMPS: u8 = 200;
/// The same, but only in one corner of the picture. All around it shows other things.
const REFLECTORS: u8 = 201;
/// The same for a cover that shows all of its lamp: no face of it is without light.
const LENSES: u8 = 202;
/// Mirrors that no picture tells from the frame around them: all that looks outwards.
const BOWLS: u8 = 203;
/// The film on windows, and the cover of a lamp, clear in front and red behind.
const GLASS: Look = Look::new(stuff::GLASS, [150, 160, 158], 10, 0);
const COVER: Look = Look::new(stuff::GLASS, [244, 246, 248], 10, 0);
const RED_COVER: Look = Look::new(stuff::GLASS, [172, 14, 14], 10, 0);

#[derive(Clone, Copy, Debug)]
struct Face {
    points: [Point; 3],
    look: Look,
}

impl Face {
    fn middle(&self) -> Vec3 {
        self.points.iter().map(|it| it.at).sum::<Vec3>() / 3.0
    }

    /// Straight out of it, and as long as twice its area.
    fn across(&self) -> Vec3 {
        let [a, b, c] = self.points.map(|it| it.at);
        (b - a).cross(c - a)
    }

    /// How high it is at a place as seen from above, if it is there.
    fn level(&self, at: Vec2) -> Option<f32> {
        let [a, b, c] = self.points.map(|it| it.at.xz() - at);
        let shares = vec3(b.perp_dot(c), c.perp_dot(a), a.perp_dot(b));
        let shares = shares / shares.element_sum();
        shares.cmpge(Vec3::ZERO).all().then(|| shares.dot(Vec3::from(self.points.map(|it| it.at.y))))
    }
}

/// Which way a car stands in its file, and how its pieces come apart.
#[derive(Clone, Copy, Debug)]
struct Stand {
    /// Which way it looks there, and how many metres a unit is.
    ahead: Vec3,
    scale: f32,
    /// Its driver sat on the left. Traffic keeps left here, so it is mirrored.
    mirrored: bool,
    /// Its doors and lids end at grooves, and not at the borders of pieces.
    grooved: bool,
    /// Where its middle is, in its own frame.
    middle: Vec3,
}

impl Stand {
    const fn new(ahead: Vec3, scale: f32, mirrored: bool) -> Self {
        Self { ahead, scale, mirrored, grooved: false, middle: Vec3::ZERO }
    }
}

/// Triangles of a piece that hang together.
#[derive(Clone, Copy, Debug)]
struct Island<'a> {
    /// Its place among all of them.
    number: usize,
    piece: &'a str,
    material: &'a str,
    picture: usize,
    low: Vec3,
    high: Vec3,
    /// Its triangles.
    count: usize,
}

impl Island<'_> {
    fn middle(&self) -> Vec3 {
        0.5 * (self.low + self.high)
    }

    /// 0 on the left and 1 on the right.
    fn side(&self) -> u8 {
        u8::from(self.middle().x < 0.0)
    }
}

/// Which part something belongs to. Parts with the same role have numbers.
type Home = (Role, u8);
const BODY: Home = (Role::Body, 0);

/// What a recipe takes out of one part for another: all that lies in front of every
/// plane.
struct Cut {
    from: Home,
    to: Home,
    planes: Vec<Vec4>,
}

/// The parts of a car so far.
#[derive(Default)]
struct Parts(Vec<(Home, Vec<Face>)>);

impl Parts {
    fn of(&mut self, home: Home) -> &mut Vec<Face> {
        let known = self.0.iter().position(|it| it.0 == home).unwrap_or_else(|| {
            self.0.push((home, Vec::new()));
            self.0.len() - 1
        });
        &mut self.0[known].1
    }
}

fn bounds<'a>(faces: impl IntoIterator<Item = &'a Face>) -> (Vec3, Vec3) {
    let places = faces.into_iter().flat_map(|it| it.points.map(|it| it.at));
    places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(at), high.max(at)))
}

/// Prepares all cars. What takes long is kept in the folder `cache` for the next time,
/// and `tell` hears how far it is.
pub fn prepare(
    downloads: &Path,
    to: &Path,
    cache: &Path,
    pictures: Option<&Path>,
    tell: impl Fn(&str),
) -> Result<(), String> {
    let asks = |what: &str| std::env::var_os(what).is_some();
    if let Some(folder) = pictures {
        std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    let mut writer = PackWriter::create(to)?;
    let mut shelf = Shelf::default();
    let mut cars = Vec::new();
    let only = std::env::var("CARS_ONLY").ok();
    // One after the other, since their pictures take a lot of memory.
    for source in recipes::all() {
        if only.as_ref().is_some_and(|only| !only.split(',').any(|it| it == source.folder)) {
            continue;
        }
        let folder = downloads.join("cars");
        let model = read(&if source.ours { crate::vehicles() } else { folder.clone() }.join(source.folder))?;
        let recipe = (source.recipe)(&model, &folder)?;
        if asks("CARS_LIST") {
            for (it, _) in apart(&model, &recipe.stand) {
                println!("{} | {} | {} | {} | {:.2} .. {:.2}", recipe.name, it.piece, it.material, it.count, it.low, it.high);
            }
            continue;
        }
        let spots = recipe.pictures.iter().map(|it| Ok(shelf.keep(&it.make(&model)?)));
        let spots: Vec<Spot> = spots.collect::<Result<_, String>>().map_err(|problem| format!("{}: {problem}", recipe.name))?;
        let (made, size) = build(&recipe, &model, &|number| spots[number])?;
        tell(&format!("{}: {} triangles in {} parts", recipe.name, made.indices.len() / 3, made.parts.len()));
        if asks("CARS_PARTS") {
            println!("    {size:?}");
            for it in &made.parts {
                println!("    {:?} on {}: {} triangles, {:.2} .. {:.2}", it.role, it.on, it.count / 3, it.low, it.high);
            }
        }
        if let Some(folder) = pictures {
            drawing::of(&made, &size).write_for_viewing(&folder.join(format!("{}.png", recipe.name)))?;
            let pages: Vec<&Image> = shelf.pages.iter().map(|it| &it[0]).collect();
            drawing::seen(&made, &pages).write_for_viewing(&folder.join(format!("{} seen.png", recipe.name)))?;
        }
        cars.push(Entry {
            name: recipe.name.into(),
            size,
            corners: writer.add(bytemuck::cast_slice(&made.corners))?,
            indices: writer.add(bytemuck::cast_slice(&made.indices))?,
            parts: made.parts,
        });
    }
    for (number, page) in shelf.pages.iter().enumerate() {
        let Some(folder) = pictures.filter(|_| only.is_none()) else { break };
        for (name, picture) in ["colours", "normals", "surfaces"].iter().zip(page) {
            let mut solid = picture.clone();
            solid.pixels.iter_mut().for_each(|it| it[3] = 255);
            solid.write_for_viewing(&folder.join(format!("cars-{number}-{name}.png")))?;
        }
    }
    if only.is_some() || asks("CARS_LIST") {
        return Err("that was all".into());
    }
    let mut blocks = Vec::new();
    let (kept, mut used): (Option<PathBuf>, Vec<PathBuf>) = (Some(cache.into()), Vec::new());
    for (number, [colours, normals, surfaces]) in shelf.pages.into_iter().enumerate() {
        let mut pack = |image: Image, content, format| {
            writer.add(&squeeze(&kept, &image.levels(content), format, &mut used)?)
        };
        blocks.push([
            pack(colours, Content::Colour, Format::Colour)?,
            pack(normals, Content::Normal, Format::Pair)?,
            pack(surfaces, Content::Numbers, Format::Numbers)?,
        ]);
        tell(&format!("page {} of pictures", number + 1));
    }
    forget(cache, &used);
    writer.finish(Index { cars, pages: blocks })
}

/// The model in a folder.
fn read(folder: &Path) -> Result<model::Model, String> {
    let files = std::fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut files = files.flatten().map(|it| it.path()).filter(|it| it.extension().is_some_and(|it| it == "glb"));
    let file = files.next().ok_or_else(|| format!("{} holds no .glb file", folder.display()))?;
    model::Model::read(&file).map_err(|problem| format!("{}: {problem}", file.display()))
}

/// Brings the wheels of a car exactly below each other on both sides, and onto the road.
/// Returns their middles, how large the largest of them is and how wide they are.
fn line_up(parts: &mut Parts, class: Class) -> Result<([Vec3; 4], f32, f32), String> {
    let own: &[usize] = match class {
        Class::Car => &[0, 1, 2, 3],
        Class::Scooter => &[0, 2],
        Class::Boat | Class::Aircraft => &[],
    };
    let (mut wheels, mut radii, mut width) = ([Vec3::ZERO; 4], [0.0_f32; 4], 0.0_f32);
    for &which in own {
        let faces = parts.of((Role::Wheel(which as u8), 0));
        if faces.is_empty() {
            return Err(format!("has no wheel {which}"));
        }
        straighten(faces);
        let (low, high) = bounds(&*faces);
        wheels[which] = 0.5 * (low + high);
        radii[which] = 0.5 * (high.y - low.y);
        width = width.max(high.x - low.x);
    }
    let goal = |which: usize| match class {
        Class::Scooter => vec3(0.0, radii[which & 2], wheels[which & 2].z),
        _ => {
            let (one, other) = (wheels[which], wheels[which ^ 1]);
            vec3(0.5 * (one.x - other.x), radii[which].max(radii[which ^ 1]), 0.5 * (one.z + other.z))
        }
    };
    let goals = [0, 1, 2, 3].map(goal);
    for &which in own {
        let shift = goals[which] - wheels[which];
        for face in parts.of((Role::Wheel(which as u8), 0)) {
            face.points.iter_mut().for_each(|it| it.at += shift);
        }
    }
    Ok((goals, radii.into_iter().fold(0.0, f32::max), width))
}

/// Follows a recipe.
fn build(recipe: &Recipe, model: &model::Model, spot: &dyn Fn(usize) -> Spot) -> Result<(Model, Size), String> {
    let mut parts = sort(recipe, model);
    let other = recipe.other.as_ref();
    let class = other.map_or(Class::Car, |it| it.class);
    let (goals, radius, width) = line_up(&mut parts, class).map_err(|it| format!("{} {it}", recipe.name))?;

    for cut in &recipe.cuts {
        let faces = std::mem::take(parts.of(cut.from));
        let (inside, outside) = carve(faces, &cut.planes);
        parts.of(cut.from).extend(outside);
        parts.of(cut.to).extend(inside);
    }
    // Whatever was only put aside for that goes back into the body.
    for (home, faces) in std::mem::take(&mut parts.0) {
        parts.of(if home.0 == Role::Body { BODY } else { home }).extend(faces);
    }
    gather(&mut parts);
    (recipe.extras)(&mut parts);

    let [low, high] = recipe.body;
    let middle = vec3(0.0, 0.5 * (low.y + high.y), 0.5 * (low.z + high.z));
    let feet = match class {
        Class::Car => footwell(&mut parts).ok_or_else(|| format!("{} has no floor", recipe.name))? - middle,
        _ => Vec3::ZERO,
    };
    let [from, to] = recipe.cabin;
    let mut half = 0.5 * (high - low);
    let wheels = match class {
        Class::Car => {
            // Walls have to meet the body before they get below a wheel, or it would climb them.
            half.x = goals.iter().fold(half.x, |most, it| most.max(it.x.abs() + 0.03));
            goals.map(|it| it - middle)
        }
        Class::Scooter => std::array::from_fn(|which| goals[which].with_x(if which % 2 == 0 { TRACK } else { -TRACK }) - middle),
        Class::Boat => [Vec3::NEG_Y * half.y; 4],
        // It stands on its skids.
        Class::Aircraft => [Vec3::NEG_Y * middle.y; 4],
    };
    let size = Size {
        body: half,
        cabin: 0.5 * (to - from),
        cabin_at: 0.5 * (from + to) - middle,
        wheels,
        wheel_radius: radius,
        wheel_width: width,
        class,
        seat: other.map_or([Vec3::ZERO, feet], |it| it.seat.map(|it| it - middle)),
        fork: other.map_or(Vec3::ZERO, |it| it.fork[0] - middle),
    };

    let fine = match class {
        Class::Car => FINE * (high.z - low.z).max(4.0) / 4.0,
        Class::Scooter => 0.7 * FINE,
        Class::Boat | Class::Aircraft => BROAD,
    };
    let light = Light::around(&parts, class, half);
    let mut made = Model { name: recipe.name.into(), ..Model::default() };
    for ((role, number), faces) in parts.0.into_iter().filter(|it| !it.1.is_empty()) {
        let wheel = matches!(role, Role::Wheel(_));
        let (mut corners, mut indices) = weld(&faces, spot);
        if let Some(it) = other.filter(|it| it.off > 0.0 && role != Role::Lid) {
            (corners, indices) = thinner(&corners, &indices, it.off);
        }
        if !wheel && role != Role::Rotor {
            divide(&mut corners, &mut indices, fine);
        }
        let own = wheel.then(|| Light::inside(&faces));
        let open = |it: &Corner| {
            let (at, way) = (Vec3::from(it.position), faces_to(it));
            own.as_ref().map_or_else(|| light.reaches(at, way), |own| 0.85 * own.reaches(at, way))
        };
        let open: Vec<f32> = corners.iter().map(open).collect();
        for (corner, open) in even_out(&corners, &indices, &open).into_iter().enumerate() {
            let it = &mut corners[corner];
            // Light gets into a lamp through its cover, and its mirrors spread it. Bright
            // paint also passes it on into gaps.
            let least = match role {
                Role::Lamp => 0.6,
                _ if it.look[0] == stuff::PAINT => 0.22,
                _ => 0.0,
            };
            let open = least + (1.0 - least) * open;
            it.normal = facing(faces_to(it), open);
            it.position = (Vec3::from(it.position) - middle).to_array();
        }
        made.add(role, &corners, &indices);
        let Some(part) = made.parts.last_mut() else { continue };
        match (role, other) {
            (Role::SteeringWheel, Some(Other { class: Class::Scooter, fork: [_, along], .. })) => part.axis = along.normalize(),
            // The stick of a helicopter turns around its lower end.
            (Role::SteeringWheel, Some(Other { class: Class::Aircraft, fork: [foot, _], .. })) => part.axis = *foot - middle,
            (Role::SteeringWheel, _) => part.axis = column(&faces),
            (Role::Motor, Some(it)) => part.axis = it.motors[usize::from(number)] - middle,
            // The large one of a helicopter, and the one at its tail.
            (Role::Rotor, _) => part.axis = if number % 2 == 0 { Vec3::Y } else { Vec3::X },
            _ => {}
        }
    }
    made.fix();
    // What a turning rotor looks like goes with its blades.
    let whirls = |it: &Part| made.corners[made.indices[it.first as usize] as usize].look[0] == stuff::WHIRL;
    let (discs, blades): (Vec<usize>, Vec<usize>) =
        (0..made.parts.len()).filter(|&it| made.parts[it].role == Role::Rotor).partition(|&it| whirls(&made.parts[it]));
    for disc in discs {
        let own = blades.iter().find(|&&it| made.parts[it].axis == made.parts[disc].axis);
        made.parts[disc].on = own.map_or(NOTHING, |&it| it as u8);
    }
    // The mirrors of a scooter stand on its handlebars, and so does a windscreen.
    if class == Class::Scooter && let Some(bars) = made.parts.iter().position(|it| it.role == Role::SteeringWheel) {
        made.parts.iter_mut().filter(|it| matches!(it.role, Role::Mirror | Role::Pane)).for_each(|it| it.on = bars as u8);
    }
    Ok((made, size))
}

/// The middle between the feet of whoever drives, on the floor.
fn footwell(parts: &mut Parts) -> Option<Vec3> {
    let (low, high) = bounds(&*parts.of((Role::SteeringWheel, 0)));
    let wheel = 0.5 * (low + high);
    // What is highest there below the wheel, at many places: mostly that is the floor, and
    // pedals or a column at a few.
    let mut found = Vec::new();
    for step in 0..28_u8 {
        let across = 0.06 * f32::from(step % 7) - 0.18;
        let at = vec2(wheel.x + across, wheel.z + 0.10 + 0.08 * f32::from(step / 7));
        let levels = parts.of(BODY).iter().filter_map(|it| it.level(at)).filter(|&it| it < wheel.y - 0.30);
        found.extend(levels.reduce(f32::max));
    }
    found.sort_by(f32::total_cmp);
    found.get(found.len() / 2).map(|&floor| vec3(wheel.x, floor, wheel.z + 0.30))
}

/// Some models came with their front wheels turned, or leaning. Turns the axle of a wheel
/// straight across the car.
fn straighten(faces: &mut [Face]) {
    let (low, high) = bounds(&*faces);
    let middle = 0.5 * (low + high);
    // A wheel reaches the least far along its axle.
    let mut spread = Mat3::ZERO;
    for face in &*faces {
        let (at, area) = (face.middle() - middle, face.across().length());
        spread += Mat3::from_cols(at * at.x, at * at.y, at * at.z) * area;
    }
    let most = spread.x_axis.x + spread.y_axis.y + spread.z_axis.z;
    let mut axle = Vec3::X;
    for _ in 0..200 {
        axle = (axle * most - spread * axle).normalize_or(Vec3::X);
    }
    let axle = axle * axle.x.signum();
    if axle.angle_between(Vec3::X) < 1.2_f32.to_radians() {
        return;
    }
    let turn = Quat::from_rotation_arc(axle, Vec3::X);
    for point in faces.iter_mut().flat_map(|it| &mut it.points) {
        point.at = middle + turn * (point.at - middle);
        point.normal = turn * point.normal;
    }
}

/// Brings all that hangs together in a model to its part.
fn sort(recipe: &Recipe, model: &model::Model) -> Parts {
    let mut parts = Parts::default();
    let mut panes = 0;
    for (island, mut faces) in apart(model, &recipe.stand) {
        let Some((mut home, look)) = (recipe.sort)(&island) else { continue };
        let picture = model.materials[island.picture].colour.as_ref();
        for face in &mut faces {
            face.look = look;
            if look.stuff >= LAMPS {
                face.look.stuff = shines(look.stuff, picture, face, 0.55 * recipe.body[1].z);
            }
        }
        if home.0 == Role::Pane {
            // Both sides of the same sheet are one part.
            let twin = parts.0.iter().find(|it| {
                let (from, to) = bounds(&it.1);
                it.0.0 == Role::Pane && (0.5 * (from + to)).distance(island.middle()) < 0.07
            });
            home.1 = twin.map_or(panes, |it| it.0.1);
            panes += u8::from(twin.is_none());
        }
        parts.of(home).extend(faces);
    }
    parts
}

/// Takes a model apart into all that hangs together, and brings that into the car's
/// frame.
fn apart<'a>(model: &'a model::Model, stand: &Stand) -> Vec<(Island<'a>, Vec<Face>)> {
    let left = Vec3::Y.cross(stand.ahead) * if stand.mirrored { -1.0 } else { 1.0 };
    // The rows of a matrix are the axes of the car.
    let turn = Mat3::from_cols(left, Vec3::Y, stand.ahead).transpose();
    let floor = model.pieces.iter().flat_map(|it| &it.places).map(|it| it.y).fold(f32::MAX, f32::min);
    let place = |at: Vec3| turn * (at - Vec3::Y * floor) * stand.scale - stand.middle;

    let mut islands = Vec::new();
    for piece in &model.pieces {
        let point = |it: u32| Point {
            at: place(piece.places[it as usize]),
            normal: (turn * piece.normals[it as usize]).normalize_or(Vec3::Y),
            uv: piece.uvs[it as usize],
        };
        let mut faces = Vec::with_capacity(piece.triangles.len() / 3);
        for it in piece.triangles.chunks_exact(3) {
            let mut points = [0, 1, 2].map(|corner| point(it[corner]));
            if stand.mirrored {
                points.swap(1, 2);
            }
            faces.push(Face { points, look: PAINT });
        }
        let numbers = if stand.grooved { between_grooves(&faces) } else { touching(&faces) };
        let mut known = HashMap::new();
        let mut own: Vec<Vec<Face>> = Vec::new();
        for (face, number) in faces.into_iter().zip(numbers) {
            let next = own.len();
            let island = *known.entry(number).or_insert(next);
            if island == next {
                own.push(Vec::new());
            }
            if face.across().length_squared() > 1e-16 {
                own[island].push(face);
            }
        }
        for faces in own.into_iter().filter(|it| !it.is_empty()) {
            let (low, high) = bounds(&faces);
            let island = Island {
                number: islands.len(),
                piece: &piece.name,
                material: &model.materials[piece.material].name,
                picture: piece.material,
                low,
                high,
                count: faces.len(),
            };
            islands.push((island, faces));
        }
    }
    islands
}

/// Corners in the same place belong together, whatever their normals are.
fn same_places(faces: &[Face]) -> (Vec<[usize; 3]>, usize) {
    let mut known = HashMap::new();
    let mut number = |it: &Point| {
        let next = known.len();
        *known.entry(it.at.to_array().map(|it| (it * 2e4).round() as i32)).or_insert(next)
    };
    let corners = faces.iter().map(|it| it.points.each_ref().map(&mut number)).collect();
    (corners, known.len())
}

/// The same number for all faces that hang together at their corners.
fn touching(faces: &[Face]) -> Vec<usize> {
    let (corners, places) = same_places(faces);
    let mut above: Vec<usize> = (0..places).collect();
    for it in &corners {
        let [a, b, c] = it.map(|it| root(&mut above, it));
        above[a] = c;
        above[b] = c;
    }
    corners.iter().map(|it| root(&mut above, it[0])).collect()
}

/// The same number for all faces that hang together along their edges, but not across
/// the bottom of a groove: there, two narrow strips meet that face each other.
fn between_grooves(faces: &[Face]) -> Vec<usize> {
    /// So wide the sides of a groove are at most, in metres.
    const NARROW: f32 = 0.03;
    /// The cosine of the least angle between them.
    const SHARP: f32 = 0.85;
    let (corners, _) = same_places(faces);
    let shape = |face: &Face| {
        let across = face.across();
        let [a, b, c] = face.points.map(|it| it.at);
        let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
        (across.normalize_or_zero(), across.length() / longest.max(1e-9), face.middle())
    };
    let shapes: Vec<(Vec3, f32, Vec3)> = faces.iter().map(shape).collect();
    let mut above: Vec<usize> = (0..faces.len()).collect();
    let mut first: HashMap<[usize; 2], usize> = HashMap::new();
    for (face, it) in corners.iter().enumerate() {
        for (a, b) in [(it[0], it[1]), (it[1], it[2]), (it[2], it[0])] {
            let other = *first.entry([a.min(b), a.max(b)]).or_insert(face);
            let ((way, wide, middle), (facing, width, at)) = (shapes[face], shapes[other]);
            let hollow = (middle - at).dot(facing) > 1e-5 && way.dot(facing) < SHARP;
            if !(hollow && wide < NARROW && width < NARROW) {
                let (one, two) = (root(&mut above, face), root(&mut above, other));
                above[one] = two;
            }
        }
    }
    (0..faces.len()).map(|it| root(&mut above, it)).collect()
}

/// Which light a face of a lamp is, by its colour in the picture. What lies further ahead
/// or behind than `end` belongs to the lamps there, whichever way it looks.
fn shines(lamp: u8, picture: Option<&Image>, face: &Face, end: f32) -> u8 {
    let at = face.middle().z;
    let ahead = if at.abs() > end { at > 0.0 } else { face.across().z > 0.0 };
    if lamp == BOWLS {
        let out = face.across().normalize_or_zero().z * if ahead { 1.0 } else { -1.0 };
        return if out < 0.35 { stuff::PLAIN } else if ahead { stuff::HEAD } else { stuff::TAIL };
    }
    let Some(picture) = picture else { return stuff::PLAIN };
    let uv = face.points.map(|it| it.uv);
    let middle = uv.iter().sum::<Vec2>() / 3.0;
    let place = middle - middle.floor();
    if lamp == REFLECTORS && !(place.cmpge(vec2(0.684, 0.333)).all() && place.y < 0.672) {
        return stuff::PLAIN;
    }
    // A face can cover several colours: the average of a few places decides.
    let spots = if lamp == LENSES { vec![0.0, 0.45, 0.8] } else { vec![0.0] };
    let spots: Vec<Vec2> = spots.iter().flat_map(|&far| uv.map(|it| middle.lerp(it, far))).collect();
    let [r, g, b] = spots.iter().map(|&it| Vec3::from(shown(picture, it))).sum::<Vec3>().to_array().map(|it| it / spots.len() as f32);
    match () {
        _ if lamp != LENSES && r.max(g).max(b) < 0.03 => stuff::PLAIN,
        _ if r > 6.0 * g || (!ahead && r > 2.5 * g && r > 2.5 * b) => stuff::TAIL,
        _ if r > 1.5 * g && g > 1.8 * b => stuff::BLINK,
        _ if ahead => stuff::HEAD,
        // Dark lenses behind are red ones.
        _ if r.max(g).max(b) < 0.03 => stuff::TAIL,
        _ => stuff::BACK,
    }
}

/// The colour of a picture at a place, in linear light.
fn shown(picture: &Image, uv: Vec2) -> [f32; 3] {
    let at = (uv - uv.floor()) * vec2(picture.width as f32, picture.height as f32);
    let index = (at.y as u32).min(picture.height - 1) * picture.width + (at.x as u32).min(picture.width - 1);
    let [r, g, b, _] = picture.pixels[index as usize].map(linear);
    [r, g, b]
}

fn root(above: &mut [usize], mut at: usize) -> usize {
    while above[at] != at {
        above[at] = above[above[at]];
        at = above[at];
    }
    at
}

/// Small things on a door, a lid or a bumper go along with it: handles, rubber
/// around windows, wipers, bars of a grille.
fn gather(parts: &mut Parts) {
    let holders: Vec<(Home, Vec3, Vec3)> = parts
        .0
        .iter()
        .filter(|(home, _)| matches!(home.0, Role::Door | Role::Boot | Role::Flap | Role::FrontBumper | Role::BackBumper))
        .map(|(home, faces)| (*home, bounds(faces)))
        .map(|(home, (low, high))| (home, low, high))
        .collect();
    let faces = std::mem::take(parts.of(BODY));
    // Islands once more, now of all that is left.
    let mut known = HashMap::new();
    let mut above: Vec<usize> = Vec::new();
    let mut first = Vec::with_capacity(faces.len());
    for face in &faces {
        let numbers = face.points.map(|it| {
            let key = (it.at.to_array().map(|it| (it * 2e4).round() as i32), face.look.stuff, face.look.picture);
            *known.entry(key).or_insert_with(|| {
                above.push(above.len());
                above.len() - 1
            })
        });
        let roots = numbers.map(|it| root(&mut above, it));
        above[roots[0]] = roots[2];
        let middle = root(&mut above, roots[1]);
        above[middle] = roots[2];
        first.push(numbers[0]);
    }
    let mut islands: HashMap<usize, Vec<Face>> = HashMap::new();
    let mut order = Vec::new();
    for (face, first) in faces.into_iter().zip(first) {
        let island = root(&mut above, first);
        islands.entry(island).or_insert_with(|| {
            order.push(island);
            Vec::new()
        });
        islands.entry(island).or_default().push(face);
    }
    for island in order {
        let faces = islands.remove(&island).unwrap_or_default();
        let (low, high) = bounds(&faces);
        let holds = holders.iter().find(|(home, from, to)| {
            let more = if home.0 == Role::Door { vec3(0.05, 0.02, 0.02) } else { vec3(0.02, 0.03, 0.05) };
            low.cmpge(*from - more).all() && high.cmple(*to + more).all()
        });
        parts.of(holds.map_or(BODY, |it| it.0)).extend(faces);
    }
}

/// Divides a face where a value is zero, into what lies above that and below it.
fn split(face: &Face, value: impl Fn(&Point) -> f32) -> [Vec<Face>; 2] {
    let values = face.points.each_ref().map(value);
    if values.iter().all(|&it| it > -1e-6) {
        return [vec![*face], Vec::new()];
    }
    if values.iter().all(|&it| it < 1e-6) {
        return [Vec::new(), vec![*face]];
    }
    let (mut over, mut under) = (Vec::new(), Vec::new());
    for corner in 0..3 {
        let next = (corner + 1) % 3;
        let (a, b) = (&face.points[corner], &face.points[next]);
        let (s, t) = (values[corner], values[next]);
        if s >= 0.0 {
            over.push(*a);
        }
        if s <= 0.0 {
            under.push(*a);
        }
        if s * t < 0.0 {
            let share = s / (s - t);
            let point = Point {
                at: a.at.lerp(b.at, share),
                normal: a.normal.lerp(b.normal, share).normalize_or(a.normal),
                uv: a.uv.lerp(b.uv, share),
            };
            over.push(point);
            under.push(point);
        }
    }
    [over, under].map(|points| {
        let pairs = points.windows(2).skip(1);
        pairs.map(|pair| Face { points: [points[0], pair[0], pair[1]], look: face.look }).collect()
    })
}

/// What of some faces lies in front of all planes, and the rest.
fn carve(faces: Vec<Face>, planes: &[Vec4]) -> (Vec<Face>, Vec<Face>) {
    let (mut inside, mut outside) = (faces, Vec::new());
    for plane in planes {
        let mut left = Vec::new();
        for face in inside {
            let [front, behind] = split(&face, |it| plane.xyz().dot(it.at) + plane.w);
            left.extend(front);
            outside.extend(behind);
        }
        inside = left;
    }
    (inside, outside)
}

/// Planes around an outline whose corners turn one way, seen along an axis. All
/// that they enclose lies in front of them.
fn outline(along: Vec3, corners: &[Vec3]) -> Vec<Vec4> {
    let middle = corners.iter().sum::<Vec3>() / corners.len() as f32;
    let edges = corners.iter().zip(corners.iter().cycle().skip(1));
    edges
        .map(|(a, b)| {
            let inward = along.cross(*b - *a).normalize_or_zero();
            let inward = if inward.dot(middle - *a) < 0.0 { -inward } else { inward };
            inward.extend(-inward.dot(*a))
        })
        .collect()
}

/// The plane that everything further than this along a way lies in front of.
fn beyond(way: Vec3, from: f32) -> Vec4 {
    way.extend(-from)
}

/// Shares the corners of faces where they agree, with places in the pictures.
fn weld(faces: &[Face], spot: &dyn Fn(usize) -> Spot) -> (Vec<Corner>, Vec<u32>) {
    let mut known = HashMap::new();
    let (mut corners, mut indices) = (Vec::new(), Vec::new());
    let mut add = |face: &Face, spot: Option<Spot>| {
        let look = face.look;
        for point in &face.points {
            let uv = match spot {
                Some(it) => it.on_page(point.uv),
                None if look.stuff == stuff::WHIRL => point.uv.to_array().map(share),
                None => [0; 2],
            };
            let corner = Corner {
                position: point.at.to_array(),
                normal: facing(point.normal, 1.0),
                uv,
                tint: [look.tint[0], look.tint[1], look.tint[2], spot.map_or(NO_PICTURE, |it| it.page as u8)],
                look: [look.stuff, 0, look.rough, look.metal],
            };
            let place = point.at.to_array().map(|it| (it * 2e4).round() as i32);
            let normal = corner.normal.map(|it| it / 64);
            let next = corners.len() as u32;
            let index = *known.entry((place, normal, uv, corner.tint, corner.look)).or_insert(next);
            if index == next {
                corners.push(corner);
            }
            indices.push(index);
        }
    };
    for face in faces {
        match face.look.picture {
            Some(picture) => one_tile(face).iter().for_each(|it| add(it, Some(spot(picture)))),
            None => add(face, None),
        }
    }
    (corners, indices)
}

/// Divides a face where its picture repeats, and moves each piece into the picture.
fn one_tile(face: &Face) -> Vec<Face> {
    let low = face.points.iter().fold(Vec2::MAX, |low, it| low.min(it.uv));
    let tile = (low + 1e-4).floor();
    let mut face = *face;
    face.points.iter_mut().for_each(|it| it.uv -= tile);
    let high = face.points.iter().fold(Vec2::MIN, |high, it| high.max(it.uv));
    for (over, axis) in [(high.x, Vec2::X), (high.y, Vec2::Y)] {
        if over > 1.0 + 1e-3 {
            let halves = split(&face, |it| it.uv.dot(axis) - 1.0);
            return halves.iter().flatten().flat_map(one_tile).collect();
        }
    }
    vec![face]
}

/// The way that the column below a steering wheel points: across its rim, and ahead.
fn column(faces: &[Face]) -> Vec3 {
    let middle = faces.iter().map(Face::middle).sum::<Vec3>() / faces.len() as f32;
    let thick = |axis: Vec3| faces.iter().map(|it| (it.middle() - middle).dot(axis).abs()).sum::<f32>();
    let axes = (0..90).map(|step| {
        let (sin, cos) = (step as f32 * 2.0).to_radians().sin_cos();
        vec3(0.0, sin, cos)
    });
    let axis = axes.min_by(|a, b| thick(*a).total_cmp(&thick(*b))).unwrap_or(Vec3::Z);
    if axis.z < 0.0 { -axis } else { axis }
}

fn faces_to(it: &Corner) -> Vec3 {
    vec3(it.normal[0].into(), it.normal[1].into(), it.normal[2].into()).normalize_or(Vec3::Y)
}

/// Takes spots out of how much light reaches the corners of a part, such as those in the
/// gap beside a door, which would shine far onto it. Each corner gets the average of all
/// around it that face the same way, without the darkest and the brightest quarter.
/// Those of large triangles count more.
fn even_out(corners: &[Corner], indices: &[u32], open: &[f32]) -> Vec<f32> {
    const AROUND: f32 = 0.13;
    let place = |it: usize| Vec3::from(corners[it].position);
    let mut weights = vec![1e-7_f32; corners.len()];
    for it in indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|corner| place(it[corner] as usize));
        let area = (b - a).cross(c - a).length();
        it.iter().for_each(|&corner| weights[corner as usize] += area);
    }
    let cell = |at: Vec3| (at / AROUND).floor().to_array().map(|it| it as i32);
    let mut cells: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for index in 0..corners.len() {
        cells.entry(cell(place(index))).or_default().push(index);
    }
    let even = |index: usize| {
        let (at, way) = (place(index), faces_to(&corners[index]));
        let [x, y, z] = cell(at);
        let mut near: Vec<(f32, f32)> = Vec::new();
        for k in 0..27 {
            let Some(there) = cells.get(&[x + k % 3 - 1, y + k / 3 % 3 - 1, z + k / 9 - 1]) else { continue };
            // A few of many are enough.
            for &other in there.iter().step_by(there.len().div_ceil(60)) {
                if place(other).distance_squared(at) < AROUND * AROUND && faces_to(&corners[other]).dot(way) > 0.7 {
                    near.push((open[other], weights[other]));
                }
            }
        }
        near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let all: f32 = near.iter().map(|it| it.1).sum();
        let (mut before, mut sum, mut share) = (0.0, 0.0, 0.0);
        for (open, weight) in near {
            let part = ((before + weight).min(0.75 * all) - before.max(0.25 * all)).max(0.0);
            (sum, share, before) = (sum + open * part, share + part, before + weight);
        }
        if share > 0.0 { sum / share } else { open[index] }
    };
    (0..corners.len()).map(even).collect()
}

/// Where there is something, in a grid of small cubes, to tell how much light
/// reaches a place.
struct Light {
    low: Vec3,
    size: [usize; 3],
    full: Vec<bool>,
    /// The road counts as well. It is dark below the car, which reaches so far to the
    /// side and ahead.
    road: Option<Vec2>,
    ways: Vec<Vec3>,
}

impl Light {
    const CUBE: f32 = 0.04;
    /// Nothing further away than this takes any light.
    const FAR: f32 = 1.4;

    /// Among all parts of a car whose body is half as large as this.
    fn around(parts: &Parts, class: Class, half: Vec3) -> Self {
        let road = match class {
            Class::Car => Some(vec2(0.8, 2.1)),
            Class::Scooter => Some(vec2(half.x, half.z)),
            Class::Boat | Class::Aircraft => None,
        };
        Self::new(parts.0.iter().filter(|it| !matches!(it.0.0, Role::Lid | Role::Rotor)).flat_map(|it| &it.1), road)
    }

    /// Among some faces only.
    fn inside(faces: &[Face]) -> Self {
        Self::new(faces, None)
    }

    fn new<'a>(faces: impl IntoIterator<Item = &'a Face> + Clone, road: Option<Vec2>) -> Self {
        let (low, high) = bounds(faces.clone());
        let low = low - 2.0 * Self::CUBE;
        let size = ((high + 2.0 * Self::CUBE - low) / Self::CUBE).ceil().to_array().map(|it| it as usize);
        let mut full = vec![false; size.iter().product()];
        // Light shines through glass, and through a rotor that turns.
        for face in faces.into_iter().filter(|it| !matches!(it.look.stuff, stuff::GLASS | stuff::WHIRL)) {
            let [a, b, c] = face.points.map(|it| it.at);
            let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
            let steps = (longest / (0.45 * Self::CUBE)).ceil().max(1.0) as usize;
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let at = a + (b - a) * (i as f32 / steps as f32) + (c - a) * (j as f32 / steps as f32);
                    let [x, y, z] = ((at - low) / Self::CUBE).to_array().map(|it| it as usize);
                    full[(z * size[1] + y) * size[0] + x] = true;
                }
            }
        }
        // Ways spread evenly over half a sphere, more of them upwards.
        let count = 48;
        let ways = (0..count).map(|index| {
            let up = (1.0 - (index as f32 + 0.5) / count as f32).sqrt();
            let turn = index as f32 * 2.399_963;
            let aside = (1.0 - up * up).sqrt();
            vec3(aside * turn.cos(), aside * turn.sin(), up)
        });
        Self { low, size, full, road, ways: ways.collect() }
    }

    fn is_full(&self, at: Vec3) -> Option<bool> {
        let cube = (at - self.low) / Self::CUBE;
        let [x, y, z] = cube.to_array().map(|it| it as usize);
        let inside = cube.min_element() >= 0.0 && x < self.size[0] && y < self.size[1] && z < self.size[2];
        inside.then(|| self.full[(z * self.size[1] + y) * self.size[0] + x])
    }

    /// How much of the light around it reaches a place that faces this way, from 0 to 1.
    fn reaches(&self, at: Vec3, normal: Vec3) -> f32 {
        let aside = normal.any_orthonormal_vector();
        let turn = Mat3::from_cols(aside, normal.cross(aside), normal);
        let from = at + normal * (1.3 * Self::CUBE);
        let step = 0.75 * Self::CUBE;
        let sum: f32 = self
            .ways
            .iter()
            .map(|way| {
                let way = turn * *way;
                let mut far = 0.0;
                while far < Self::FAR {
                    let at = from + way * far;
                    if let Some(shade) = self.road && at.y < 0.0 {
                        // The road lies in the light beside the car, and in its shade below it.
                        let under = (at.x.abs() < shade.x && at.z.abs() < shade.y) || far < 0.12;
                        return if under { 0.12 } else { 0.75 };
                    }
                    match self.is_full(at) {
                        None if self.road.is_none() => break,
                        Some(true) => return 0.35 * (far / Self::FAR).powi(2),
                        _ => far += step,
                    }
                }
                if self.road.is_some() && way.y < 0.0 { 0.8 } else { 1.0 }
            })
            .sum();
        sum / self.ways.len() as f32
    }
}

/// A picture that a recipe takes from the materials of a model, or makes on its own.
struct Picture {
    side: u32,
    from: From,
    /// Letters stand in these rings, which are evened out all around: their middles,
    /// and where they begin and end, all as parts of the picture.
    rings: Rings,
    /// Takes all colour out of it.
    grey: bool,
}

type Rings = &'static [([f32; 2], [f32; 2])];

enum From {
    /// A material by its name, and what of it has the colour of the car.
    Material(&'static str, Painted),
    /// A material by its number, without what it does to its pictures: that goes into
    /// the look, so that cars can share them.
    Number(usize, Painted),
    /// Something of our own: colours, normals and surfaces.
    Own(fn(u32) -> [Image; 3]),
    /// A drawing in the repository, all of it as shiny as paint.
    Drawn(&'static str),
}

/// Which pixels of a picture show the paint of the car, whose colour can change.
#[derive(Clone, Copy, PartialEq)]
enum Painted {
    Nothing,
    /// All that is as blue as this.
    Blue([u8; 3]),
    /// All that is as bright as this grey, as part of which it begins and is all paint.
    Bright(u8, [f32; 2]),
    /// All that has nearly the same colour as this one, but no rust.
    Like([u8; 3]),
}

impl Picture {
    fn of(material: &'static str, side: u32) -> Self {
        Self::painted(material, side, Painted::Nothing)
    }

    fn painted(material: &'static str, side: u32, painted: Painted) -> Self {
        Self { side, from: From::Material(material, painted), rings: &[], grey: false }
    }

    /// Its colours with how much of the paint there is in alpha, its normals, and
    /// how much light reaches it, how rough it is and how much of a metal.
    fn make(&self, model: &model::Model) -> Result<[Image; 3], String> {
        let (material, painted, own) = match self.from {
            From::Own(make) => return Ok(make(self.side)),
            From::Drawn(file) => {
                let drawn = Image::read(&crate::vehicles().join(file))?.fitted(self.side);
                let even = |pixel| Image { pixels: vec![pixel; drawn.pixels.len()], ..drawn };
                let rest = [even([128, 128, 255, 255]), even([255, 80, 0, 255])];
                let [normals, surfaces] = rest;
                return Ok([drawn, normals, surfaces]);
            }
            From::Number(number, painted) => (&model.materials[number], painted, false),
            From::Material(name, painted) => {
                let material = model.materials.iter().find(|it| it.name == name);
                (material.ok_or_else(|| format!("there is no material {name}"))?, painted, true)
            }
        };
        let (tint, rough, metal) = if own { (material.tint, material.roughness, material.metal) } else { (Vec3::ONE, 1.0, 1.0) };
        let plain = |pixel| Image { width: 1, height: 1, pixels: vec![pixel] };
        let fit = |image: &Option<Image>, pixel, content| {
            let mut image = image.clone().unwrap_or_else(|| plain(pixel));
            self.rings.iter().for_each(|&(middle, [from, to])| even_ring(&mut image, middle.into(), from..to));
            while image.width.min(image.height) > self.side {
                image = image.halved(content);
            }
            image.fitted(self.side)
        };
        let mut colours = material.colour.clone().unwrap_or_else(|| plain([255; 4]));
        for pixel in &mut colours.pixels {
            // Holes are dark, since nothing shows through them here.
            let solid = f32::from(pixel[3]) / 255.0;
            let lit = [0, 1, 2].map(|it| linear(pixel[it]) * (0.15 + 0.85 * solid) * tint[it]);
            let grey = Vec3::from(lit).dot(vec3(0.21, 0.72, 0.07));
            let lit = if self.grey { [grey; 3] } else { lit };
            *pixel = painted.mark(lit);
        }
        let surface = [255, (rough * 255.0) as u8, (metal * 255.0) as u8, 255];
        Ok([
            fit(&Some(colours), [255; 4], Content::Colour),
            fit(&material.normals, [128, 128, 255, 255], Content::Normal),
            fit(&material.surface, surface, Content::Numbers),
        ])
    }
}

/// Gives every pixel in a ring the average of all that are as far from its middle.
fn even_ring(image: &mut Image, middle: Vec2, ring: std::ops::Range<f32>) {
    let size = vec2(image.width as f32, image.height as f32);
    let width = image.width as usize;
    let far = |index: usize| (vec2((index % width) as f32 + 0.5, (index / width) as f32 + 0.5) / size - middle).length();
    let mut sums = vec![[0.0_f32; 5]; image.width.max(image.height) as usize];
    let step = |away: f32| (away * size.max_element()) as usize;
    for (index, pixel) in image.pixels.iter().enumerate().filter(|it| ring.contains(&far(it.0))) {
        let sum = &mut sums[step(far(index))];
        (0..4).for_each(|it| sum[it] += f32::from(pixel[it]));
        sum[4] += 1.0;
    }
    for (index, pixel) in image.pixels.iter_mut().enumerate() {
        let away = far(index);
        if ring.contains(&away) {
            let sum = sums[step(away)];
            *pixel = [0, 1, 2, 3].map(|it| (sum[it] / sum[4]).round() as u8);
        }
    }
}

impl Painted {
    /// A pixel in sRGB, given in linear light. Where there is paint, it says how much
    /// darker or brighter than plain paint it is, and its alpha how much paint there is.
    fn mark(self, light: [f32; 3]) -> [u8; 4] {
        let [r, g, b] = light;
        let smooth = |from: f32, to: f32, value: f32| {
            let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (share, base) = match self {
            Self::Nothing => (0.0, 1.0),
            Self::Blue(base) => {
                let own = (linear(base[2]) - linear(base[0])) / linear(base[2]);
                (smooth(0.25, 0.8, (b - r) / b.max(1e-4) / own), base.map(linear).iter().sum::<f32>() / 3.0)
            }
            Self::Bright(base, [from, to]) => {
                let colourful = (r.max(g).max(b) - r.min(g).min(b)) / r.max(g).max(b).max(1e-4);
                let bright = (r + g + b) / 3.0 / linear(base);
                (smooth(from, to, bright) * (1.0 - smooth(0.10, 0.25, colourful)), linear(base))
            }
            Self::Like(base) => {
                let base = Vec3::from(base.map(linear));
                let own = Vec3::from(light);
                let alike = own.normalize_or_zero().dot(base.normalize());
                (smooth(0.955, 0.985, alike) * smooth(0.25, 0.45, own.length() / base.length()), base.element_sum() / 3.0)
            }
        };
        let shade = ((r + g + b) / 3.0 / base).min(1.0);
        let mixed = light.map(|it| srgb(it + (shade - it) * share));
        [mixed[0], mixed[1], mixed[2], (share * 255.0).round() as u8]
    }
}

/// Where a picture lies among the pages.
#[derive(Clone, Copy, Debug)]
struct Spot {
    page: usize,
    x: u32,
    y: u32,
    side: u32,
}

impl Spot {
    fn on_page(&self, uv: Vec2) -> [u16; 2] {
        // A little inside, so that its neighbours don't shine in.
        let edge = 1.0 / self.side as f32;
        let uv = uv.clamp(Vec2::splat(edge), Vec2::splat(1.0 - edge));
        let at = (vec2(self.x as f32, self.y as f32) + uv * self.side as f32) / SIDE as f32;
        [share(at.x), share(at.y)]
    }

    fn fill(&self, page: &mut Image, picture: &Image) {
        for y in 0..self.side {
            let row = ((self.y + y) * SIDE + self.x) as usize;
            let from = (y * self.side) as usize;
            let side = self.side as usize;
            page.pixels[row..row + side].copy_from_slice(&picture.pixels[from..from + side]);
        }
    }
}

/// Pages full of pictures, and the squares that are still free on them.
#[derive(Default)]
struct Shelf {
    pages: Vec<[Image; 3]>,
    free: Vec<Spot>,
    /// Where each picture lies, by what it shows. Many cars share theirs.
    known: HashMap<u64, Spot>,
}

impl Shelf {
    /// Finds a place for a picture, or the one that it already has.
    fn keep(&mut self, made: &[Image; 3]) -> Spot {
        let mut hasher = DefaultHasher::new();
        for image in made {
            hasher.write_u32(image.width);
            hasher.write(bytemuck::cast_slice(&image.pixels));
        }
        let shows = hasher.finish();
        if let Some(spot) = self.known.get(&shows) {
            return *spot;
        }
        let spot = self.place(made[0].width);
        for (page, made) in self.pages[spot.page].iter_mut().zip(made) {
            spot.fill(page, made);
        }
        self.known.insert(shows, spot);
        spot
    }

    /// Takes the smallest free square that fits, and divides it into quarters until it
    /// is as small as asked.
    fn place(&mut self, side: u32) -> Spot {
        let fits = (0..self.free.len()).filter(|&it| self.free[it].side >= side).min_by_key(|&it| self.free[it].side);
        let mut spot = match fits {
            Some(it) => self.free.remove(it),
            None => {
                let plain = |pixel| Image { width: SIDE, height: SIDE, pixels: vec![pixel; (SIDE * SIDE) as usize] };
                self.pages.push([plain([30, 30, 30, 0]), plain([128, 128, 0, 255]), plain([255, 200, 0, 255])]);
                Spot { page: self.pages.len() - 1, x: 0, y: 0, side: SIDE }
            }
        };
        while spot.side > side {
            let half = spot.side / 2;
            for (x, y) in [(half, 0), (0, half), (half, half)] {
                self.free.push(Spot { x: spot.x + x, y: spot.y + y, side: half, ..spot });
            }
            spot.side = half;
        }
        spot
    }
}
