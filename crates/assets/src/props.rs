//! Props: the boats, benches, crates and bags that came out of Tripo. scripts/props/make.py has
//! made several versions of each for different distances, with a picture of its own for each.
//! Here all of them are packed together for the GPU: their triangles into two lists, and their
//! pictures next to each other onto large pages.

use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::library::{forget, squeeze};
use crate::{Content, Format, Image, Pack, PackWriter};

pub const FILE: &str = "props.pack";
/// Pixels along each side of a page, and how many times it is there, each time half as large.
/// The smallest pictures have a pixel left on the last one.
pub const SIDE: u32 = 2048;
pub const LEVELS: usize = 6;
/// Pixels along each side of the tiles that are compressed by themselves. The last level of one still has whole blocks.
const TILE: u32 = 256;
/// Goes up whenever old packs stop making sense.
const EDITION: u32 = 1;
/// Numbers for each corner in the files of make.py: its place, which way it faces, its place in
/// the picture, and how much of its surroundings it sees.
const NUMBERS: usize = 9;

/// Matches `PropCorner` in props.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub position: [f32; 3],
    /// Which way it faces, and how much of its surroundings it sees.
    pub normal: [i8; 4],
    /// Its place on a page, and which one that is.
    pub uv: [u16; 2],
    pub page: u32,
}

/// One version of a prop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Version {
    /// Its share of all indices. They count from its first corner.
    pub indices: Range<u32>,
    pub base: i32,
    /// How far its surface is off from that of the model, and how much of it one pixel of its
    /// picture covers, in metres.
    pub off: f32,
    pub texel: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Model {
    pub name: String,
    pub low: Vec3,
    pub high: Vec3,
    /// The finest first.
    pub versions: Vec<Version>,
    /// Closes an open boat, so that no sea is drawn inside of it.
    pub lid: Option<Version>,
}

#[derive(Serialize, Deserialize)]
struct Index {
    edition: u32,
    models: Vec<Model>,
    corners: usize,
    indices: usize,
    /// For each page the blocks with its colours, which have the roughness in alpha, and with its
    /// normals, which say there how much of a metal it is.
    pages: Vec<[usize; 2]>,
}

/// All finished props on disk.
pub struct Props {
    pack: Pack<Index>,
}

impl Props {
    pub fn open(path: &Path) -> Result<Self, String> {
        let pack: Pack<Index> = Pack::open(path)?;
        if pack.about.edition != EDITION {
            return Err(format!("{} was made by another version of the app", path.display()));
        }
        Ok(Self { pack })
    }

    pub fn models(&self) -> &[Model] {
        &self.pack.about.models
    }

    /// Every corner and every index, as they go to the GPU.
    pub fn triangles(&mut self) -> Result<[Vec<u8>; 2], String> {
        let (corners, indices) = (self.pack.about.corners, self.pack.about.indices);
        Ok([self.pack.read(corners)?, self.pack.read(indices)?])
    }

    pub fn pages(&self) -> usize {
        self.pack.about.pages.len()
    }

    /// The compressed colours and normals of a page, with all their levels.
    pub fn page(&mut self, page: usize) -> Result<[Vec<u8>; 2], String> {
        let blocks = *self.pack.about.pages.get(page).ok_or("the library has no such page")?;
        Ok([self.pack.read(blocks[0])?, self.pack.read(blocks[1])?])
    }
}

/// What make.py has written into the file of a prop.
#[derive(Deserialize)]
struct Made {
    low: Vec3,
    high: Vec3,
    levels: Vec<MadeLevel>,
    lid: Option<Lid>,
}

#[derive(Deserialize)]
struct MadeLevel {
    off: f32,
    texel: f32,
    /// Pixels along each side of its picture.
    side: u32,
    /// The first of its four blocks: corners, indices, colours, and one below the other three
    /// parts of its normals, its roughness, and how much of a metal it is.
    first: usize,
}

/// The outline of a hull at a height: how far it reaches to both sides, and where that is
/// along it.
#[derive(Deserialize)]
struct Lid {
    height: f32,
    pairs: Vec<[f32; 3]>,
}

/// Where a picture goes: its corner and its side on a page, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Spot {
    page: usize,
    x: u32,
    y: u32,
    side: u32,
}

/// Finds places for square pictures whose sides are powers of two, the largest first. Each lies
/// on a multiple of its own side, so that none ever mixes with its neighbours as pages shrink.
fn arrange(sides: &[u32]) -> (Vec<Spot>, usize) {
    let mut order: Vec<usize> = (0..sides.len()).collect();
    order.sort_by_key(|&it| std::cmp::Reverse(sides[it]));
    let mut spots = vec![Spot::default(); sides.len()];
    // How much of all pages is full, in pixels, along a curve that fills one square after another.
    let mut full = 0_u64;
    let page = u64::from(SIDE) * u64::from(SIDE);
    for it in order {
        let side = sides[it];
        let within = (full % page) as u32;
        let mut spot = Spot { page: (full / page) as usize, x: 0, y: 0, side };
        for bit in 0..SIDE.ilog2() {
            spot.x |= (within >> (2 * bit) & 1) << bit;
            spot.y |= (within >> (2 * bit + 1) & 1) << bit;
        }
        spots[it] = spot;
        full += u64::from(side) * u64::from(side);
    }
    (spots, full.div_ceil(page) as usize)
}

/// Both pictures of a page while it is put together.
struct Page {
    colours: Image,
    normals: Image,
}

impl Page {
    fn new() -> Self {
        let plain = |texel| Image { width: SIDE, height: SIDE, pixels: vec![texel; (SIDE * SIDE) as usize] };
        Self { colours: plain([128, 128, 128, 200]), normals: plain([128, 255, 128, 0]) }
    }

    /// `parts` has its five pictures one below the other.
    fn put(&mut self, spot: Spot, colour: &Image, parts: &Image) {
        let side = spot.side;
        let part = |number: u32, x: u32, y: u32| parts.pixels[((number * side + y) * side + x) as usize][0];
        for y in 0..side {
            for x in 0..side {
                let at = ((spot.y + y) * SIDE + spot.x + x) as usize;
                let [r, g, b, _] = colour.pixels[(y * side + x) as usize];
                self.colours.pixels[at] = [r, g, b, part(3, x, y)];
                self.normals.pixels[at] = [part(0, x, y), part(1, x, y), part(2, x, y), part(4, x, y)];
            }
        }
    }
}

/// Packs every prop that make.py has made. Pictures that have not changed since the last time
/// come out of the cache.
pub fn prepare(made: &Path, to: &Path, cache: &Path, pictures: Option<&Path>, tell: impl Fn(&str)) -> Result<(), String> {
    let mut files: Vec<PathBuf> = fs::read_dir(made)
        .map_err(|error| format!("{}: {error}", made.display()))?
        .filter_map(|it| Some(it.ok()?.path()))
        .filter(|it| it.extension().is_some_and(|it| it == "prop"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("{} has no props", made.display()));
    }
    let mut packs = files.iter().map(|it| Pack::open(it)).collect::<Result<Vec<Pack<Made>>, _>>()?;
    let sides: Vec<u32> = packs.iter().flat_map(|it| it.about.levels.iter().map(|it| it.side)).collect();
    if let Some(side) = sides.iter().find(|it| !it.is_power_of_two() || **it > SIDE) {
        return Err(format!("a picture with {side} pixels on each side does not fit"));
    }
    let (spots, count) = arrange(&sides);
    let mut pages: Vec<Page> = (0..count).map(|_| Page::new()).collect();
    let (mut corners, mut indices): (Vec<Corner>, Vec<u32>) = Default::default();
    let mut models = Vec::new();
    let mut next = spots.iter();
    for (file, pack) in files.iter().zip(&mut packs) {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut versions = Vec::new();
        for level in std::mem::take(&mut pack.about.levels) {
            let spot = *next.next().expect("there is one for each");
            let read = |pack: &mut Pack<Made>, block| pack.read(level.first + block);
            let picture = |bytes: Vec<u8>, high: u32| {
                let image = Image::decode(&bytes).map_err(|problem| format!("{name}: {problem}"))?;
                let fits = image.width == level.side && image.height == high * level.side;
                if fits { Ok(image) } else { Err(format!("a picture of {name} has another size than it should")) }
            };
            let (colour, parts) = (picture(read(pack, 2)?, 1)?, picture(read(pack, 3)?, 5)?);
            pages[spot.page].put(spot, &colour, &parts);
            let numbers: Vec<f32> = bytemuck::pod_collect_to_vec(&read(pack, 0)?);
            let own: Vec<u32> = bytemuck::pod_collect_to_vec(&read(pack, 1)?);
            if own.iter().any(|&it| it as usize >= numbers.len() / NUMBERS) {
                return Err(format!("{name} is damaged"));
            }
            let own_corners = numbers.chunks_exact(NUMBERS).map(|it| corner(it, spot));
            let (indices, base) = add(&mut corners, &mut indices, own_corners, own);
            versions.push(Version { indices, base, off: level.off, texel: level.texel });
        }
        let Made { low, high, ref lid, .. } = pack.about;
        let lid = lid.as_ref().map(|it| {
            let (edge, own) = closed(it);
            let (indices, base) = add(&mut corners, &mut indices, edge.into_iter(), own);
            Version { indices, base, off: 0.0, texel: 0.0 }
        });
        let triangles = versions.iter().map(|it: &Version| (it.indices.len() / 3).to_string()).collect::<Vec<_>>().join(", ");
        tell(&format!("{name}: {triangles} triangles"));
        models.push(Model { name, low, high, versions, lid });
    }

    let mut writer = PackWriter::create(to)?;
    let (corners, indices) = (writer.add(bytemuck::cast_slice(&corners))?, writer.add(bytemuck::cast_slice(&indices))?);
    let mut used = Vec::new();
    let mut blocks = Vec::new();
    let kept = Some(cache.to_path_buf());
    for (number, page) in pages.into_iter().enumerate() {
        if let Some(folder) = pictures {
            fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            let solid = |it: &Image| Image { pixels: it.pixels.iter().map(|&[r, g, b, _]| [r, g, b, 255]).collect(), ..*it };
            solid(&page.colours).write_for_viewing(&folder.join(format!("props-{number}-colours.png")))?;
            solid(&page.normals).write_for_viewing(&folder.join(format!("props-{number}-normals.png")))?;
        }
        let mut add = |image: Image, content, format| writer.add(&squeezed(&kept, &image, content, format, &mut used)?);
        blocks.push([add(page.colours, Content::Colour, Format::Colour)?, add(page.normals, Content::Numbers, Format::Numbers)?]);
        tell(&format!("page {number}"));
    }
    forget(cache, &used);
    writer.finish(Index { edition: EDITION, models, corners, indices, pages: blocks })
}

/// Compresses a page with all its levels, tile by tile. A picture lies on a multiple of its own side, so its tiles stay
/// the same when others come before it, and come out of the cache wherever they have moved to.
fn squeezed(cache: &Option<PathBuf>, page: &Image, content: Content, format: Format, used: &mut Vec<PathBuf>) -> Result<Vec<u8>, String> {
    let across = SIDE / TILE;
    let tile = |number: u32| {
        let (x, y) = (number % across * TILE, number / across * TILE);
        let row = |line: u32| ((y + line) * SIDE + x) as usize;
        Image { width: TILE, height: TILE, pixels: (0..TILE).flat_map(|line| page.pixels[row(line)..][..TILE as usize].iter().copied()).collect() }
    };
    let tiles = (0..across * across).map(|number| {
        let mut levels = tile(number).levels(content);
        levels.truncate(LEVELS);
        squeeze(cache, &levels, format, used)
    });
    let tiles: Vec<Vec<u8>> = tiles.collect::<Result<_, _>>()?;
    let mut whole = Vec::with_capacity(tiles.iter().map(Vec::len).sum());
    // Where a level begins in a tile.
    let mut first = 0;
    for level in 0..LEVELS {
        let (row, rows) = (format.row(TILE >> level) as usize, (TILE >> level) as usize / 4);
        for tiles in tiles.chunks(across as usize) {
            for line in 0..rows {
                let from = first + line * row;
                tiles.iter().for_each(|it| whole.extend_from_slice(&it[from..from + row]));
            }
        }
        first += rows * row;
    }
    Ok(whole)
}

/// Returns its share of the indices, and its first corner.
fn add(corners: &mut Vec<Corner>, indices: &mut Vec<u32>, some: impl Iterator<Item = Corner>, own: Vec<u32>) -> (Range<u32>, i32) {
    let (first, base) = (indices.len() as u32, corners.len() as i32);
    corners.extend(some);
    indices.extend(own);
    (first..indices.len() as u32, base)
}

fn corner(numbers: &[f32], spot: Spot) -> Corner {
    let way = |it: usize| (numbers[3 + it].clamp(-1.0, 1.0) * 127.0).round() as i8;
    let along = |from: u32, share: f32| {
        let at = (from as f32 + share.clamp(0.0, 1.0) * spot.side as f32) / SIDE as f32;
        (at * 65535.0).round() as u16
    };
    Corner {
        position: [numbers[0], numbers[1], numbers[2]],
        normal: [way(0), way(1), way(2), (numbers[8].clamp(0.0, 1.0) * 127.0).round() as i8],
        uv: [along(spot.x, numbers[6]), along(spot.y, numbers[7])],
        page: spot.page as u32,
    }
}

/// A sheet between both sides of a hull.
fn closed(lid: &Lid) -> (Vec<Corner>, Vec<u32>) {
    let edge = |x: f32, z: f32| Corner { position: [x, lid.height, z], normal: [0, 127, 0, 127], uv: [0; 2], page: 0 };
    let corners = lid.pairs.iter().flat_map(|&[left, right, z]| [edge(left, z), edge(right, z)]).collect();
    let steps = (0..(lid.pairs.len() as u32).saturating_sub(1)).map(|it| 2 * it);
    (corners, steps.flat_map(|it| [it, it + 1, it + 2, it + 2, it + 1, it + 3]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_the_same_whether_it_is_compressed_in_tiles_or_whole() {
        let texel = |it: u32| [(it % 251) as u8, (it / SIDE % 241) as u8, (it / 977 % 239) as u8, (it / 64 % 256) as u8];
        let page = Image { width: SIDE, height: SIDE, pixels: (0..SIDE * SIDE).map(|it| if it % SIDE < 512 { texel(it) } else { [90, 80, 70, 255] }).collect() };
        // BC5 takes a moment where BC7 would take a minute.
        let mut levels = Image { pixels: page.pixels.clone(), ..page }.levels(Content::Numbers);
        levels.truncate(LEVELS);
        let whole = squeeze(&None, &levels, Format::Pair, &mut Vec::new()).unwrap();
        assert!(whole == squeezed(&None, &levels[0], Content::Numbers, Format::Pair, &mut Vec::new()).unwrap());
    }

    #[test]
    fn pictures_lie_next_to_each_other_and_not_on_top_of_each_other() {
        let sides = [1024, 64, 2048, 256, 1024, 1024, 128, 1024, 256, 1024, 64];
        let (spots, pages) = arrange(&sides);
        assert_eq!(pages, 3);
        for (one, side) in spots.iter().zip(sides) {
            assert_eq!(one.side, side);
            assert!(one.page < pages && one.x % side == 0 && one.y % side == 0);
            assert!(one.x + side <= SIDE && one.y + side <= SIDE);
        }
        for (index, a) in spots.iter().enumerate() {
            for b in &spots[..index] {
                let apart = a.page != b.page
                    || a.x >= b.x + b.side
                    || b.x >= a.x + a.side
                    || a.y >= b.y + b.side
                    || b.y >= a.y + a.side;
                assert!(apart, "{a:?} lies on {b:?}");
            }
        }
    }

    #[test]
    fn a_lid_joins_both_sides_of_a_hull() {
        let lid = Lid { height: 0.3, pairs: vec![[-0.1, 0.1, 3.0], [-0.5, 0.5, 0.0], [-0.1, 0.1, -3.0]] };
        let (corners, indices) = closed(&lid);
        assert_eq!((corners.len(), indices.len()), (6, 12));
        let area: f32 = indices
            .chunks_exact(3)
            .map(|it| {
                let [a, b, c] = [0, 1, 2].map(|corner| Vec3::from(corners[it[corner] as usize].position));
                0.5 * (b - a).cross(c - a).length()
            })
            .sum();
        assert!((area - 3.6).abs() < 1e-4, "{area} square metres");
    }
}
