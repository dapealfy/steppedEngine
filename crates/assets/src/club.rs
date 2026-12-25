//! The night club, as scripts/club/build.py has left it in the downloads: its corners
//! with the light that Blender worked out for them, its pictures, and how bright it is
//! in the air of its rooms, for whoever walks through them.
//!
//! In its own axes x counts to the right as seen from the street, y up, and z inwards.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};

use crate::library::{forget, squeeze};
use crate::{Content, Format, Image, Pack, PackWriter};

pub const FILE: &str = "club.pack";
/// The pictures lie in four stacks: colours, large and small, and surfaces, large and
/// small. So many pixels each has along its sides.
pub const SIDES: [u32; 4] = [1024, 512, 1024, 512];
/// How many places in its air have their light measured: to the right, up, and inwards.
pub const AIR: [u32; 3] = [33, 16, 51];
/// Its rooms, as scripts/club/pieces.py counts them, and the size of the pictures of what
/// one sees around in each, with how many levels they have. See scripts/club/rooms.py.
pub const ROOMS: usize = 11;
pub const VIEW: [u32; 3] = [512, 256, 6];
/// The brightest light that a corner can keep, and the brightest wash of the dance floor.
/// Match club.wgsl.
const BRIGHTEST: f32 = 16.0;
const WASHED: f32 = 4.0;
/// Tints up to this many times as bright as white, for things that shine.
const SHINES: f32 = 16.0;

/// A corner of a triangle. Matches club.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    pub normal: [i8; 4],
    pub uv: [f32; 2],
    /// Its place in the light map, or the light of the lamps itself.
    pub light: [u16; 4],
    /// How much of the sky it sees, how much of both washes reaches it, and 255 if all of
    /// this is its own light instead of the map's.
    pub wash: [u8; 4],
    /// Its material, its room, how many times brighter it is than its tint, and how much it
    /// sways, as flames do.
    pub look: [u8; 4],
    /// Linear, not sRGB.
    pub tint: [u8; 4],
}

/// In which order the club is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    Solid,
    /// With holes, as leaves have.
    Cut,
    Glass,
}

/// Triangles that lie close to each other, in one room.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub step: Step,
    pub room: u8,
    /// 0 for things of a metre and more, up to 3 for the smallest.
    pub size: u8,
    pub first: u32,
    pub count: u32,
    pub low: Vec3,
    pub high: Vec3,
}

/// What something is made of.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stuff {
    /// The stack and the layer of its colours and of its surface.
    pub colours: Option<[u32; 2]>,
    pub surface: Option<[u32; 2]>,
    /// One of the kinds in scripts/club/materials.py.
    pub kind: u8,
    pub rough: f32,
    /// Negative if its picture says so.
    pub metal: f32,
    pub relief: f32,
}

/// Places in the air where the light is known, on a grid.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Air {
    pub low: Vec3,
    pub step: Vec3,
    pub count: [u32; 3],
}

#[derive(Serialize, Deserialize)]
struct Index {
    corners: usize,
    indices: usize,
    groups: Vec<Group>,
    stuffs: Vec<Stuff>,
    /// The block with each layer of every stack.
    layers: [Vec<usize>; 4],
    side: u32,
    light: [usize; 2],
    air: Air,
    air_light: [usize; 2],
    views: usize,
}

/// The finished club on disk.
pub struct Club {
    pack: Pack<Index>,
}

/// Its triangles, and everything else that is small.
pub struct Body {
    pub corners: Vec<Corner>,
    pub indices: Vec<u32>,
    pub groups: Vec<Group>,
    pub stuffs: Vec<Stuff>,
    pub air: Air,
}

/// The light in one map: that of the lamps as shared exponents, and the sky and the washes
/// as four bytes.
pub struct Light {
    pub size: [u32; 3],
    pub lamps: Vec<u32>,
    pub others: Vec<[u8; 4]>,
}

impl Club {
    pub fn open(path: &Path) -> Result<Self, String> {
        Ok(Self { pack: Pack::open(path)? })
    }

    pub fn body(&mut self) -> Result<Body, String> {
        let (corners, indices) = (self.pack.about.corners, self.pack.about.indices);
        let corners: Vec<Corner> = cast(&self.pack.read(corners)?)?;
        let indices: Vec<u32> = cast(&self.pack.read(indices)?)?;
        let about = &self.pack.about;
        let whole = about.groups.iter().all(|it| (it.first + it.count) as usize <= indices.len());
        if !whole || indices.iter().any(|&index| index as usize >= corners.len()) {
            return Err("the club is damaged in the library".into());
        }
        Ok(Body { corners, indices, groups: about.groups.clone(), stuffs: about.stuffs.clone(), air: about.air })
    }

    /// How many pictures there are in each stack.
    pub fn layers(&self) -> [usize; 4] {
        [0, 1, 2, 3].map(|stack| self.pack.about.layers[stack].len())
    }

    /// A picture with all its levels.
    pub fn layer(&mut self, stack: usize, layer: usize) -> Result<Vec<u8>, String> {
        self.pack.read(self.pack.about.layers[stack][layer])
    }

    /// The light on the large walls and floors.
    pub fn light(&mut self) -> Result<Light, String> {
        let [lamps, others] = self.pack.about.light;
        let side = self.pack.about.side;
        Ok(Light { size: [side, side, 1], lamps: cast(&self.pack.read(lamps)?)?, others: cast(&self.pack.read(others)?)? })
    }

    /// What one sees around in every room, level after level: four bytes for each pixel, of
    /// which the last one says how much of the sky is hidden.
    pub fn views(&mut self) -> Result<Vec<u8>, String> {
        let views = self.pack.read(self.pack.about.views)?;
        if views.len() == size_of_views() { Ok(views) } else { Err("the club is damaged in the library".into()) }
    }

    /// The light in the air: six grids side by side, for what faces right, left, up, down,
    /// inwards and outwards.
    pub fn air(&mut self) -> Result<Light, String> {
        let [lamps, others] = self.pack.about.air_light;
        let [x, y, z] = self.pack.about.air.count;
        Ok(Light { size: [6 * x, y, z], lamps: cast(&self.pack.read(lamps)?)?, others: cast(&self.pack.read(others)?)? })
    }
}

fn size_of_views() -> usize {
    (0..VIEW[2]).map(|level| 4 * ROOMS * (VIEW[0] >> level) as usize * (VIEW[1] >> level) as usize).sum()
}

fn cast<T: Pod>(bytes: &[u8]) -> Result<Vec<T>, String> {
    if !bytes.len().is_multiple_of(size_of::<T>()) {
        return Err("the club is damaged in the library".into());
    }
    Ok(bytemuck::pod_collect_to_vec(bytes))
}

// What scripts/club/build.py has written.

/// Where the models that others have made bear names, some of them of real companies: from
/// left and top to right and bottom, in pictures of 1024 by 1024 pixels. Nothing in the
/// game does, so they are painted over.
const NAMES: [(&str, &[[u32; 4]]); 7] = [
    ("Television_01", &[[382, 710, 473, 730], [511, 760, 533, 846], [853, 56, 880, 113]]),
    ("television_02", &[[275, 458, 290, 534]]),
    ("boombox", &[[12, 117, 40, 134]]),
    ("CashRegister_01", &[[783, 438, 800, 531]]),
    (
        "korean_public_payphone_01",
        &[
            [143, 319, 190, 437],
            [403, 338, 488, 461],
            [330, 28, 378, 76],
            [310, 84, 346, 117],
            [338, 110, 368, 148],
            [18, 22, 122, 64],
            [325, 170, 370, 190],
            [763, 565, 785, 620],
        ],
    ),
    ("vintage_telephone_wall_clock", &[[220, 181, 245, 206], [229, 204, 251, 230], [185, 208, 200, 230], [190, 224, 205, 241]]),
    ("filmstrip_projector_8mm", &[[289, 488, 343, 519], [451, 562, 470, 631]]),
];

#[derive(Deserialize)]
struct Blob {
    offset: usize,
    length: usize,
    shape: Vec<usize>,
}

#[derive(Deserialize)]
struct Made {
    corners: Blob,
    owners: Blob,
    indices: Blob,
    lamps: Blob,
    others: Blob,
    air_lamps: Blob,
    air_others: Blob,
    side: u32,
    materials: Vec<MadeStuff>,
    pictures: Vec<MadePicture>,
    chunks: Vec<MadeGroup>,
    air: MadeAir,
}

/// Files with a colour, what is left out, the relief, and how rough and metallic it is. Then
/// how many texels it has along each side, and whether it has holes.
#[derive(Deserialize)]
struct MadePicture(String, Option<String>, Option<String>, Option<String>, u32, bool);

#[derive(Deserialize)]
struct MadeStuff {
    name: String,
    picture: i64,
    kind: u8,
    rough: f32,
    metal: f32,
    relief: f32,
}

#[derive(Deserialize)]
struct MadeGroup {
    step: u8,
    room: u8,
    size: u8,
    first: u32,
    count: u32,
    low: [f32; 3],
    high: [f32; 3],
}

/// What assets/town/club/club.json says about its rooms, among much else.
#[derive(Deserialize)]
struct MadePlan {
    spaces: Vec<MadeSpace>,
}

#[derive(Deserialize)]
struct MadeSpace {
    room: u8,
    low: [f32; 3],
    high: [f32; 3],
}

#[derive(Deserialize)]
struct MadeAir {
    low: [f32; 3],
    step: [f32; 3],
    count: [u32; 3],
}

/// From Blender's axes, where z is up, to those of the club.
fn turned([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x, z, y)
}

/// Prepares the club. What takes long is kept in the folder `cache` for the next time, and
/// `tell` hears how far it is.
pub fn prepare(downloads: &Path, to: &Path, cache: &Path, pictures: Option<&Path>, tell: impl Fn(&str)) -> Result<(), String> {
    let folder = downloads.join("club");
    let read = |name: &str| fs::read(folder.join(name)).map_err(|error| format!("{}: {error}", folder.join(name).display()));
    let made: Made = serde_json::from_slice(&read("club.json")?).map_err(|error| format!("club.json: {error}"))?;
    let bytes = read("club.bin")?;
    let blob = |it: &Blob| bytes.get(it.offset..it.offset + it.length).ok_or("club.bin is too short".to_owned());
    let numbers = |it: &Blob| Ok::<Vec<f32>, String>(bytemuck::pod_collect_to_vec(blob(it)?));

    // Its corners.
    let wide = made.corners.shape[1];
    let rows = numbers(&made.corners)?;
    let owners: Vec<u16> = bytemuck::pod_collect_to_vec(blob(&made.owners)?);
    let flames: Vec<bool> = made.materials.iter().map(|it| it.name.contains("flame")).collect();
    let corners = rows.chunks_exact(wide).zip(owners.chunks_exact(3));
    let corners: Vec<Corner> = corners.map(|(row, owner)| corner(row, owner, flames[usize::from(owner[0])])).collect();
    let mut indices: Vec<u32> = bytemuck::pod_collect_to_vec(blob(&made.indices)?);
    tell(&format!("{} corners, {} triangles", corners.len(), indices.len() / 3));
    let groups = made.chunks.iter().map(|it| Group {
        step: [Step::Solid, Step::Cut, Step::Glass][usize::from(it.step).min(2)],
        room: it.room,
        size: it.size,
        first: it.first,
        count: it.count,
        low: turned(it.low),
        high: turned(it.high),
    });
    let mut groups: Vec<Group> = groups.collect();
    let root = downloads.parent().and_then(Path::parent).ok_or("the downloads lie nowhere")?;
    let plan = fs::read(root.join("assets/town/club/club.json")).map_err(|error| format!("the plan of the club: {error}"))?;
    let plan: MadePlan = serde_json::from_slice(&plan).map_err(|error| format!("the plan of the club: {error}"))?;
    let spaces: Vec<Space> = plan.spaces.iter().map(|it| (it.room, turned(it.low), turned(it.high))).collect();
    let before = (indices.len(), groups.len());
    share(&corners, &mut indices, &mut groups, &spaces);
    tell(&format!("{} triangles in {} groups reach into other rooms", (indices.len() - before.0) / 3, groups.len() - before.1));
    let mut pack = PackWriter::create(to)?;
    let corners_at = pack.add(bytemuck::cast_slice(&corners))?;
    let indices_at = pack.add(bytemuck::cast_slice(&indices))?;

    // Its pictures.
    let mut layers: [Vec<usize>; 4] = Default::default();
    let mut spots = Vec::new();
    let mut used = Vec::new();
    let keep = Some(cache.to_path_buf());
    let mut seen: [HashMap<Vec<u8>, u32>; 4] = Default::default();
    for (number, MadePicture(colour, alpha, normal, arm, side, holes)) in made.pictures.iter().enumerate() {
        let small = usize::from(*side <= SIDES[1]);
        // Models bring their own materials, whose names say from which file.
        let of_model = made.materials.iter().any(|it| it.picture == number as i64 && it.name.contains('/'));
        let stacks = [small, if of_model { 3 } else { 2 + small }];
        let sources = [Some(colour.as_str()), alpha.as_deref(), normal.as_deref(), arm.as_deref()];
        let [colours, mut surfaces] = picture(root, sources, SIDES[small], *holes)?;
        while surfaces.width > SIDES[stacks[1]] {
            surfaces = surfaces.halved(Content::Normal);
        }
        if let Some(folder) = pictures {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            colours.write_for_viewing(&folder.join(format!("{number:03}.png")))?;
        }
        let content = if *holes { Content::Cutout } else { Content::Colour };
        let colours = squeeze(&keep, &colours.levels(content), Format::Colour, &mut used)?;
        let surfaces = squeeze(&keep, &surfaces.levels(Content::Normal), Format::Numbers, &mut used)?;
        let mut own = [None; 2];
        for ((spot, stack), blocks) in own.iter_mut().zip(stacks).zip([colours, surfaces]) {
            let layer = match seen[stack].get(&blocks) {
                Some(&layer) => layer,
                None => {
                    let layer = layers[stack].len() as u32;
                    layers[stack].push(pack.add(&blocks)?);
                    seen[stack].insert(blocks, layer);
                    layer
                }
            };
            *spot = Some([stack as u32, layer]);
        }
        spots.push(own);
        if number % 20 == 19 {
            tell(&format!("{} of {} pictures", number + 1, made.pictures.len()));
        }
    }
    forget(cache, &used);
    let stuffs = made.materials.iter().map(|it| {
        let [colours, surface] = usize::try_from(it.picture).ok().and_then(|it| spots.get(it).copied()).unwrap_or_default();
        Stuff { colours, surface, kind: it.kind, rough: it.rough, metal: it.metal, relief: it.relief }
    });
    let stuffs: Vec<Stuff> = stuffs.collect();
    if !films_follow(&stuffs) {
        return Err("a countdown needs its film right behind it in scripts/club/materials.py".into());
    }

    // Its light.
    let lamps: Vec<u32> = numbers(&made.lamps)?.chunks_exact(3).map(|it| shared([it[0], it[1], it[2]])).collect();
    let others: Vec<[u8; 4]> = numbers(&made.others)?.chunks_exact(3).map(|it| changing([it[0], it[1], it[2]])).collect();
    let light = [pack.add(bytemuck::cast_slice(&lamps))?, pack.add(bytemuck::cast_slice(&others))?];
    let (lamps, others) = (numbers(&made.air_lamps)?, numbers(&made.air_others)?);
    let [across, inwards, up] = made.air.count.map(|it| it as usize);
    if [across, up, inwards] != AIR.map(|it| it as usize) {
        return Err("scripts/club/bake.py and club.rs do not agree on the grid in the air".into());
    }
    // Blender's directions in the order of the shader: right, left, up, down, in, out.
    const FACES: [usize; 6] = [0, 1, 4, 5, 2, 3];
    let mut all = Vec::with_capacity(6 * across * inwards * up);
    for z in 0..inwards {
        for y in 0..up {
            for face in FACES {
                all.extend((0..across).map(|x| 3 * (6 * ((x * inwards + z) * up + y) + face)));
            }
        }
    }
    let three = |list: &[f32], at: usize| [list[at], list[at + 1], list[at + 2]];
    let lamps: Vec<u32> = all.iter().map(|&at| shared(three(&lamps, at))).collect();
    let others: Vec<[u8; 4]> = all.iter().map(|&at| changing(three(&others, at))).collect();
    let air_light = [pack.add(bytemuck::cast_slice(&lamps))?, pack.add(bytemuck::cast_slice(&others))?];
    let views = read("rooms.bin")?;
    if views.len() != size_of_views() {
        return Err("rooms.bin does not fit: run scripts/club/build.py again with `rooms`".into());
    }
    let views = pack.add(&views)?;
    let air = Air { low: turned(made.air.low), step: turned(made.air.step), count: [across as u32, up as u32, inwards as u32] };
    pack.finish(Index {
        corners: corners_at,
        indices: indices_at,
        groups,
        stuffs,
        layers,
        side: made.side,
        light,
        air,
        air_light,
        views,
    })
}

/// A number from 0 to `most`, with more steps where it is dark.
fn coded(value: f32, most: f32, steps: f32) -> f32 {
    ((value.max(0.0) / most).min(1.0).sqrt() * steps).round()
}

fn changing([sky, a, b]: [f32; 3]) -> [u8; 4] {
    [coded(sky, 1.0, 255.0) as u8, coded(a, WASHED, 255.0) as u8, coded(b, WASHED, 255.0) as u8, 0]
}

/// Position, normal, place in its picture, tint, place in the light map, and its own light:
/// see `write` in scripts/club/bake.py. The picture of a flame says how far up a corner is.
fn corner(row: &[f32], owner: &[u16], flame: bool) -> Corner {
    let part = |it: f32| (it.clamp(-1.0, 1.0) * 127.0).round() as i8;
    let normal = turned([row[3], row[4], row[5]]);
    let mapped = owner[2] != 0;
    let glow = row[8].max(row[9]).max(row[10]).max(1.0);
    let light = if mapped {
        [row[12], row[13], 0.0, 0.0].map(|it| (it.clamp(0.0, 1.0) * 65535.0).round() as u16)
    } else {
        [row[14], row[15], row[16], 0.0].map(|it| coded(it, BRIGHTEST, 65535.0) as u16)
    };
    let [sky, a, b, _] = changing([row[17], row[18], row[19]]);
    // Things that shine say so with a brightness of their own.
    let bright = (glow * row[11].max(0.0)).max(1.0);
    Corner {
        position: turned([row[0], row[1], row[2]]).to_array(),
        normal: [part(normal.x), part(normal.y), part(normal.z), 0],
        uv: [row[6], 1.0 - row[7]],
        light,
        wash: [sky, a, b, if mapped { 0 } else { 255 }],
        look: [owner[0].min(255) as u8, owner[1] as u8, (bright.min(SHINES).log2() / SHINES.log2() * 255.0).round() as u8, if flame { (row[7].clamp(0.0, 1.0) * 255.0) as u8 } else { 0 }],
        tint: [row[8] / glow, row[9] / glow, row[10] / glow, 1.0].map(|it| (it.clamp(0.0, 1.0) * 255.0).round() as u8),
    }
}

/// Three numbers with nine bits each and one exponent, as GPUs read them.
fn shared(light: [f32; 3]) -> u32 {
    const MOST: f32 = 65408.0;
    let [r, g, b] = light.map(|it| if it.is_finite() { it.clamp(0.0, MOST) } else { 0.0 });
    let most = r.max(g).max(b);
    let mut exponent = (most.max(f32::MIN_POSITIVE).log2().floor() as i32).max(-16) + 16;
    let step = |exponent: i32| 2.0_f32.powi(exponent - 24);
    if (most / step(exponent)).round() >= 512.0 {
        exponent += 1;
    }
    let part = |it: f32| ((it / step(exponent)).round() as u32).min(511);
    part(r) | part(g) << 9 | part(b) << 18 | (exponent as u32) << 27
}

/// A material's colours with how solid they are, and its surface: two parts of its normal,
/// how rough and how much of a metal it is.
fn picture(root: &Path, [colour, alpha, normal, arm]: [Option<&str>; 4], side: u32, holes: bool) -> Result<[Image; 2], String> {
    let read = |path: &str| -> Result<Image, String> {
        let path = root.join(PathBuf::from(path));
        let mut image = Image::read(&path)?;
        let named = NAMES.iter().filter(|it| path.iter().any(|part| part == it.0));
        named.flat_map(|it| it.1).for_each(|&part| paint_over(&mut image, part));
        Ok(image.fitted(side))
    };
    let mut colours = read(colour.ok_or("a picture without colours")?)?;
    if let Some(alpha) = alpha {
        let alpha = read(alpha)?;
        colours.pixels.iter_mut().zip(&alpha.pixels).for_each(|(to, from)| to[3] = from[0]);
    } else if !holes {
        colours.pixels.iter_mut().for_each(|it| it[3] = 255);
    }
    let mut surfaces = Image { width: side, height: side, pixels: vec![[128, 128, 255, 0]; (side * side) as usize] };
    if let Some(normal) = normal {
        let normal = read(normal)?;
        // The picture counts its rows from the top, and its normals upwards.
        surfaces.pixels.iter_mut().zip(&normal.pixels).for_each(|(to, from)| (to[0], to[1]) = (from[0], 255 - from[1]));
    }
    if let Some(arm) = arm {
        let arm = read(arm)?;
        for ((to, from), colour) in surfaces.pixels.iter_mut().zip(&arm.pixels).zip(&mut colours.pixels) {
            (to[2], to[3]) = (from[1], from[2]);
            // Its joints and cracks stay dark whatever light falls on it.
            let open = 0.35 + 0.65 * f32::from(from[0]) / 255.0;
            for part in &mut colour[..3] {
                *part = crate::srgb(crate::linear(*part) * open);
            }
        }
    }
    Ok([colours, surfaces])
}

/// Fills a part of a picture with what is around it: the closer an edge, the more of what
/// lies beyond it.
fn paint_over(image: &mut Image, part: [u32; 4]) {
    const BEYOND: usize = 3;
    let (wide, high) = (image.width as usize, image.height as usize);
    let [x0, x1] = [part[0], part[2]].map(|it| it as usize * wide / 1024);
    let [y0, y1] = [part[1], part[3]].map(|it| it as usize * high / 1024);
    let middle = |places: &mut dyn Iterator<Item = (usize, usize)>| -> [f32; 4] {
        let (mut sum, mut count) = ([0.0; 4], 0.0);
        for (x, y) in places {
            let pixel = image.pixels[y.min(high - 1) * wide + x.min(wide - 1)];
            (0..4).for_each(|it| sum[it] += f32::from(pixel[it]));
            count += 1.0;
        }
        sum.map(|it| it / count)
    };
    let above: Vec<_> = (x0..x1).map(|x| middle(&mut (1..=BEYOND).map(|it| (x, y0.saturating_sub(it))))).collect();
    let below: Vec<_> = (x0..x1).map(|x| middle(&mut (0..BEYOND).map(|it| (x, y1 + it)))).collect();
    let left: Vec<_> = (y0..y1).map(|y| middle(&mut (1..=BEYOND).map(|it| (x0.saturating_sub(it), y)))).collect();
    let right: Vec<_> = (y0..y1).map(|y| middle(&mut (0..BEYOND).map(|it| (x1 + it, y)))).collect();
    for y in y0..y1 {
        for x in x0..x1 {
            let near = [y - y0, y1 - 1 - y, x - x0, x1 - 1 - x].map(|it| 1.0 / (it as f32 + 0.5));
            let from = [above[x - x0], below[x - x0], left[y - y0], right[y - y0]];
            image.pixels[y * wide + x] = std::array::from_fn(|channel| {
                let sum: f32 = near.iter().zip(&from).map(|(share, it)| share * it[channel]).sum();
                (sum / near.iter().sum::<f32>()).round() as u8
            });
        }
    }
}

/// A room, and how far it reaches.
type Space = (u8, Vec3, Vec3);

/// Makes another group, for the room that they reach into, of all triangles that do not
/// keep to their own: the wall that two rooms share, the leaves and the frames of doors.
/// Without that they were gone for whoever sees only that room.
fn share(corners: &[Corner], indices: &mut Vec<u32>, groups: &mut Vec<Group>, spaces: &[Space]) {
    // What lies under the open sky is one large room. The last of these is seen from
    // nowhere else.
    const OUTSIDE: [u8; 4] = [0, 1, 9, 10];
    const SHELL: u8 = 10;
    /// Above this there are only roofs outside, and ceilings hide them from the rooms.
    const ROOFS: f32 = 8.0;
    let around = |room: u8| if OUTSIDE.contains(&room) { 0 } else { room };
    let inside = |at: Vec3, (_, low, high): &Space| at.cmpge(*low).all() && at.cmple(*high).all();
    let room_of = |at: Vec3| spaces.iter().find(|it| inside(at, it)).map_or(0, |it| around(it.0));
    for index in 0..groups.len() {
        let group = groups[index];
        let own = around(group.room);
        let keeps = spaces.iter().any(|it| around(it.0) == own && inside(group.low - 0.05, it) && inside(group.high + 0.05, it));
        if group.room == SHELL || keeps {
            continue;
        }
        let mut others: BTreeMap<u8, Vec<u32>> = BTreeMap::new();
        for first in (group.first..group.first + group.count).step_by(3).map(|it| it as usize) {
            let triangle = [indices[first], indices[first + 1], indices[first + 2]];
            let [a, b, c] = triangle.map(|it| Vec3::from(corners[it as usize].position));
            let faces: Vec3 = triangle.iter().map(|&it| Vec3::from_slice(&corners[it as usize].normal.map(f32::from))).sum();
            // A little in front of it, all over, but not quite at its edges.
            let middle = (a + b + c) / 3.0 + 0.03 * faces.normalize_or_zero();
            let steps = (a.distance(b).max(b.distance(c)).max(c.distance(a)) / 0.4).ceil().clamp(1.0, 48.0) as u32;
            for (u, v) in (0..=steps).flat_map(|u| (0..=steps - u).map(move |v| (u, v))) {
                let [u, v] = [u, v].map(|it| it as f32 / steps as f32 - 1.0 / 3.0);
                let at = middle + 0.96 * (u * (a - c) + v * (b - c));
                let room = room_of(at);
                if room != own && (at.y < ROOFS || own * room != 0) {
                    let list = others.entry(room).or_default();
                    if !list.ends_with(&triangle) {
                        list.extend(triangle);
                    }
                }
            }
        }
        for (room, list) in others {
            let places = || list.iter().map(|&it| Vec3::from(corners[it as usize].position));
            groups.push(Group {
                room,
                first: indices.len() as u32,
                count: list.len() as u32,
                low: places().fold(Vec3::MAX, Vec3::min),
                high: places().fold(Vec3::MIN, Vec3::max),
                ..group
            });
            indices.extend(list);
        }
    }
}

/// Whether every screen that counts down, which has no pictures to a beat, comes right
/// before the one with the film: `on_screen` in club.wgsl goes on there.
fn films_follow(stuffs: &[Stuff]) -> bool {
    const SCREEN: u8 = 6;
    let runs = |it: &Stuff| it.kind == SCREEN && it.relief > 0.0;
    (0..stuffs.len()).filter(|&it| stuffs[it].kind == SCREEN && !runs(&stuffs[it])).all(|it| stuffs.get(it + 1).is_some_and(runs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wall_along_two_rooms_belongs_to_both() {
        // Two rooms behind each other, 5 m long, with one wall to their right, and a door
        // leaf from outside that stands open into the first.
        let spaces = [(4, vec3(0.0, 0.0, 0.0), vec3(6.0, 4.0, 5.0)), (6, vec3(0.0, 0.0, 5.0), vec3(6.0, 4.0, 10.0))];
        let quad = |places: [[f32; 3]; 4], normal| places.map(|position| Corner { position, normal, ..Corner::default() });
        let wall = quad([[5.9, 0.0, 0.0], [5.9, 0.0, 10.0], [5.9, 4.0, 10.0], [5.9, 4.0, 0.0]], [-127, 0, 0, 0]);
        let lamp = quad([[1.0, 1.0, 1.0], [1.0, 1.0, 1.2], [1.0, 1.2, 1.2], [1.0, 1.2, 1.0]], [127, 0, 0, 0]);
        let leaf = quad([[2.0, 0.0, -0.1], [2.0, 0.0, 0.8], [2.0, 2.0, 0.8], [2.0, 2.0, -0.1]], [127, 0, 0, 0]);
        let corners = [wall, lamp, leaf].concat();
        let mut indices: Vec<u32> = (0..3).flat_map(|it| [0, 1, 2, 0, 2, 3].map(|corner| 4 * it + corner)).collect();
        let group = |room, first, count, low, high| Group { step: Step::Solid, room, size: 1, first, count, low, high };
        let mut groups = vec![
            group(4, 0, 12, vec3(1.0, 0.0, 0.0), vec3(5.9, 4.0, 10.0)),
            group(1, 12, 6, vec3(2.0, 0.0, -0.1), vec3(2.0, 2.0, 0.8)),
        ];
        share(&corners, &mut indices, &mut groups, &spaces);
        assert_eq!(groups.len(), 4, "{groups:?}");
        assert_eq!((groups[2].room, groups[2].count, &indices[18..24]), (6, 6, &[0, 1, 2, 0, 2, 3][..]), "the wall, but not the lamp");
        assert_eq!((groups[2].low, groups[2].high), (vec3(5.9, 0.0, 0.0), vec3(5.9, 4.0, 10.0)));
        assert_eq!((groups[3].room, groups[3].count, &indices[24..]), (4, 6, &[8, 9, 10, 8, 10, 11][..]), "the open door");
    }

    #[test]
    fn a_countdown_needs_a_film() {
        let stuff = |kind, relief| Stuff { colours: None, surface: None, kind, rough: 2.0, metal: 2.0, relief };
        let (wood, countdown, film) = (stuff(0, 0.0), stuff(6, 0.0), stuff(6, 6.0));
        assert!(films_follow(&[wood, countdown, film, wood]) && films_follow(&[film, wood]));
        assert!(!films_follow(&[wood, countdown, wood, film]) && !films_follow(&[film, countdown]));
    }

    #[test]
    fn names_are_painted_over() {
        let mut image = Image { width: 64, height: 64, pixels: vec![[90, 80, 70, 255]; 64 * 64] };
        let part = [320, 480, 640, 560];
        for y in 30..35 {
            (20..40).for_each(|x| image.pixels[y * 64 + x] = [255, 0, 0, 255]);
        }
        image.pixels[0] = [1, 2, 3, 4];
        paint_over(&mut image, part);
        assert_eq!(image.pixels[0], [1, 2, 3, 4], "only that part changes");
        assert!(image.pixels[1..].iter().all(|&it| it == [90, 80, 70, 255]));
    }

    /// What a GPU makes of the shared exponent.
    fn read(code: u32) -> [f32; 3] {
        let step = 2.0_f32.powi((code >> 27) as i32 - 24);
        [code & 511, code >> 9 & 511, code >> 18 & 511].map(|it| it as f32 * step)
    }

    #[test]
    fn light_survives_its_code() {
        for light in [[0.0, 0.0, 0.0], [0.02, 0.013, 0.007], [1.0, 0.5, 0.25], [15.0, 3.0, 0.1], [0.9999, 0.0, 0.0]] {
            let back = read(shared(light));
            let most = light.into_iter().fold(0.0, f32::max);
            assert!(light.iter().zip(back).all(|(a, b)| (a - b).abs() <= most / 400.0 + 1e-5), "{light:?} became {back:?}");
        }
        assert_eq!(read(shared([f32::NAN, -1.0, 0.0])), [0.0; 3]);
    }

    #[test]
    fn a_corner_keeps_what_it_is() {
        let mut row = vec![1.0, 2.0, 3.0, 0.0, 0.0, 1.0, 0.25, 0.25, 4.0, 2.0, 1.0, 1.0, 0.5, 0.5, 4.0, 1.0, 0.0, 1.0, 0.0, 1.0];
        let own = corner(&row, &[7, 3, 0], false);
        assert_eq!((own.look[3], corner(&row, &[7, 3, 0], true).look[3]), (0, 63), "a quarter up in a flame");
        assert_eq!((own.position, own.normal), ([1.0, 3.0, 2.0], [0, 127, 0, 0]), "Blender's z is up");
        assert_eq!((own.uv, own.look[0], own.look[1]), ([0.25, 0.75], 7, 3));
        assert_eq!((own.look[2], own.tint), (128, [255, 128, 64, 255]), "it shines four times as bright as white");
        assert_eq!((own.light[0], own.wash), (32768, [255, 0, 128, 255]));
        row[8..11].fill(0.5);
        let mapped = corner(&row, &[7, 3, 1], false);
        assert_eq!((mapped.light, mapped.wash[3], mapped.look[2]), ([32768, 32768, 0, 0], 0, 0));
    }
}
