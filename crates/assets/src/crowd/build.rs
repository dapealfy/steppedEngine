//! Packs the parts that scripts/character/npcs has written: bodies, heads, clothes and
//! shoes. Works out what can be worn together, and what of it nobody can see then.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use glam::{Mat3, Vec2, Vec3, Vec4};
use meshopt::SimplifyOptions;
use serde::Deserialize;

use super::{
    About, Attire, Body, Bone, Corner, FINE_SIDE, FINGER_BONES, Feet, Fine, Flat, Garment, Hands, Head, LEVELS, MOST_HEAVIER, MOST_MOVED, MOST_OFF,
    Moves, Piece, Rib, SHAPES, SIDE, Sex, Shoes, Skirt, Tuck, Wardrobe, mix, stuff,
};
use crate::{Content, Format, Image, PackWriter, compress};

/// How a part begins.
const START: &[u8] = b"PEOPLE 2";

/// How far each version may be off: in metres, in the direction that a surface faces, in
/// pixels of the picture, and in the share a bone has in a place.
const MAY_BE_OFF: [[f32; 4]; LEVELS] = [
    [0.0004, 0.12, 2.0, 0.05],
    [0.0012, 0.30, 6.0, 0.12],
    [0.0036, 0.60, 20.0, 0.28],
    [0.0100, 0.95, 70.0, 0.55],
    [0.0240, 1.60, 200.0, 0.90],
];
/// How many triangles each version has at most, whatever that costs.
const MOST: [(Kind, [usize; LEVELS]); 10] = [
    (Kind::Body, [13_000, 6_000, 2_000, 700, 260]),
    (Kind::Head, [8_500, 3_400, 1_200, 420, 140]),
    // From close by they are drawn as they came.
    (Kind::Fine, [usize::MAX, 12_000, 3_200, 700, 200]),
    (Kind::Whole, [9_500, 4_200, 1_300, 420, 130]),
    (Kind::Costume, [32_000, 12_000, 3_400, 800, 220]),
    (Kind::Garment, [7_500, 3_200, 950, 300, 90]),
    (Kind::Woven, [usize::MAX, 6_500, 1_500, 380, 100]),
    (Kind::Hands, [26_000, 8_000, 1_800, 480, 160]),
    (Kind::Chest, [10_000, 3_000, 700, 180, 60]),
    (Kind::Shoes, [2_200, 1_000, 380, 130, 44]),
];
/// How much of its surface a part has to keep in a coarser version.
const KEEPS: f32 = 0.35;
/// How many triangles of a head are for its face alone. People look at faces first, and curly
/// hair would otherwise take nearly all that a head may have.
const FACES: [usize; LEVELS] = [1000, 420, 150, 54, 18];
const FINE_FACES: [usize; LEVELS] = [usize::MAX, 6_500, 1_500, 260, 60];
/// How many triangles both eyes of a fine head have, and up to which version one can see its
/// teeth, its lashes, and what somebody wears on it.
const EYES: [usize; LEVELS] = [usize::MAX, usize::MAX, 260, 72, 24];
const SEEN_UNTIL: [(u8, usize); 5] = [(stuff::TOOTH, 2), (stuff::GUM, 2), (stuff::LASH, 1), (stuff::GOLD, 1), (stuff::HORN, 2)];
/// For each version, how deep below clothes something has to be so that nobody can see it
/// from outside, in metres, and how much more of that where the clothes stand off.
const DEEP: [[f32; 2]; LEVELS] = [[0.016, 1.2], [0.014, 1.0], [0.010, 0.6], [0.004, 0.2], [0.0, 0.0]];
/// Feet begin below this height, and come with the shoes.
const ANKLE: f32 = 0.105;
/// How far down the upper arm those of the shared body end where somebody has their own, which
/// begin a little above that.
const ARMLESS: f32 = 0.27;
/// The skin of the body ends this far above a cut through the neck, which itself is at this share
/// of the way from the lower joint of the neck to the upper one: see `pulled_up` in rest.py.
const NECK_ENDS: f32 = 0.018;
const NECK_CUT: f32 = 0.42;
/// Tops that are cut out further than others, so that one also sees skin below where a collar
/// would be, and down to which height that is there.
const CUT_OUT: [(&str, f32); 2] = [("f-blouse", 1.28), ("m-undershirt", 1.20)];
/// What everybody can wear at the beach and nowhere else.
const SWIMWEAR: [&str; 3] = ["f-swimsuit", "f-bikini-sport-0", "f-bikini-tropical-0"];
/// What the men wear around their hips who sing for the fire dance.
const SINGS: &str = "m-kecak-cloth";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Body,
    Head,
    /// The head of somebody in the story.
    Fine,
    Whole,
    /// Somebody who dances for others, all of them or half: carved masks, gold and fringes.
    Costume,
    Garment,
    /// What only somebody in the story wears, their arms, and their chest in an open shirt.
    Woven,
    Hands,
    Chest,
    Shoes,
}

#[derive(Deserialize)]
struct RawBone {
    name: String,
    parent: String,
    at: Vec3,
}

/// What a file says about itself. Every kind of part has only some of it.
#[derive(Deserialize)]
struct Header {
    name: String,
    kind: String,
    sex: Sex,
    #[serde(default)]
    size: [u32; 2],
    #[serde(default)]
    bones: Vec<RawBone>,
    #[serde(default)]
    tall: f32,
    #[serde(default)]
    thigh: [f32; 2],
    #[serde(default)]
    shin: [f32; 2],
    #[serde(default)]
    wide: f32,
    #[serde(default)]
    lift: f32,
    feet: Option<Feet>,
    #[serde(default)]
    fabric: Vec3,
    #[serde(default)]
    dyed: f32,
    #[serde(default)]
    shines: f32,
    skirt: Option<Skirt>,
    #[serde(default)]
    eyes: Vec<Vec3>,
    #[serde(default)]
    mouth: Vec3,
    #[serde(default)]
    hair: [u8; 3],
    #[serde(default)]
    skin: [u8; 3],
    #[serde(default)]
    balls: Vec<Vec4>,
    #[serde(default)]
    nose: Vec3,
    #[serde(default)]
    nape: f32,
    #[serde(default)]
    iris: f32,
    /// What a chest is seen in, and which places of the body lie below it.
    #[serde(default)]
    shirt: String,
    #[serde(default)]
    hides: Vec<Vec3>,
    arrays: HashMap<String, [usize; 2]>,
}

/// A part as the scripts wrote it.
struct Part {
    path: PathBuf,
    header: Header,
    data: Vec<u8>,
    places: Vec<Vec3>,
    normals: Vec<[f32; 3]>,
    uv: Vec<Vec2>,
    bones: Vec<[u8; 4]>,
    weights: Vec<[f32; 4]>,
    open: Vec<f32>,
    heavier: Vec<Vec3>,
    corners: Vec<u32>,
    off: Vec<f32>,
    /// Which corners belong to a face, and to no hair.
    face: Vec<bool>,
    /// What each corner is made of, and which picture it has.
    stuff: Vec<u8>,
    layer: u32,
    /// How wet each corner of a fine head is, and which of its `rows` tells how it moves: a
    /// place and a way for each shape. The first row is for those that never do.
    wet: Vec<f32>,
    moves: Vec<u32>,
    rows: Vec<[[f32; 6]; SHAPES]>,
}

impl Part {
    fn read(path: &Path) -> Result<Self, String> {
        let wrong = |what: &str| format!("{}: {what}", path.display());
        let file = std::fs::read(path).map_err(|error| wrong(&error.to_string()))?;
        let rest = file.strip_prefix(START).ok_or_else(|| wrong("this is no part from scripts/character/npcs"))?;
        let (length, rest) = rest.split_first_chunk::<4>().ok_or_else(|| wrong("it ends too early"))?;
        let (text, data) = rest.split_at_checked(u32::from_le_bytes(*length) as usize).ok_or_else(|| wrong("it ends too early"))?;
        let header: Header = serde_json::from_slice(text).map_err(|error| wrong(&error.to_string()))?;
        let mut it = Self {
            path: path.into(),
            header,
            data: data.to_vec(),
            places: Vec::new(),
            normals: Vec::new(),
            uv: Vec::new(),
            bones: Vec::new(),
            weights: Vec::new(),
            open: Vec::new(),
            heavier: Vec::new(),
            corners: Vec::new(),
            off: Vec::new(),
            face: Vec::new(),
            stuff: Vec::new(),
            layer: 0,
            wet: Vec::new(),
            moves: Vec::new(),
            rows: Vec::new(),
        };
        it.places = it.list("places")?;
        it.normals = it.list("normals")?;
        it.uv = it.list("uv")?;
        it.bones = it.list("bones")?;
        it.weights = it.list("weights")?;
        it.open = it.list("openness")?;
        it.heavier = it.list("heavier")?;
        it.corners = it.list("corners")?;
        let count = it.places.len();
        it.off = if it.has("off") { it.list("off")? } else { vec![0.0; count] };
        it.face = if it.has("hair") {
            let hair: Vec<f32> = it.list("hair")?;
            it.places.iter().zip(hair).map(|(&at, hair)| hair < 0.5 && it.in_face(at)).collect()
        } else {
            vec![false; count]
        };
        it.stuff = if it.has("stuff") { it.list("stuff")? } else { vec![0; count] };
        it.wet = if it.has("wet") { it.list("wet")? } else { vec![0.0; count] };
        it.moves = if it.has("moves") { it.list("moves")? } else { vec![0; count] };
        it.rows = if it.has("shapes") { it.list("shapes")? } else { vec![[[0.0; 6]; SHAPES]] };
        let lengths = [it.normals.len(), it.uv.len(), it.bones.len(), it.weights.len(), it.open.len(), it.heavier.len(), it.off.len(), it.face.len()];
        let more = [it.stuff.len(), it.wet.len(), it.moves.len()];
        let fits = lengths.iter().chain(&more).all(|&it| it == count) && it.moves.iter().all(|&row| (row as usize) < it.rows.len());
        if !fits || it.corners.iter().any(|&it| it as usize >= count) {
            return Err(wrong("its lists don't fit together"));
        }
        Ok(it)
    }

    /// Whether a place on a head lies in its face, from the chin to the forehead and as far
    /// back as the ears.
    fn in_face(&self, at: Vec3) -> bool {
        let [aside, up, ahead] = (at - self.header.mouth).to_array();
        Vec3::new(aside / 0.080, (up - 0.028) / 0.100, (ahead + 0.01).min(0.0) / 0.105).length() < 1.0
    }

    fn has(&self, name: &str) -> bool {
        self.header.arrays.contains_key(name)
    }

    fn list<T: bytemuck::AnyBitPattern + bytemuck::NoUninit>(&self, name: &str) -> Result<Vec<T>, String> {
        let wrong = |what: &str| format!("{}: {what}", self.path.display());
        let &[from, length] = self.header.arrays.get(name).ok_or_else(|| wrong(&format!("it lacks {name}")))?;
        let bytes = self.data.get(from..from + length).ok_or_else(|| wrong(&format!("{name} ends too early")))?;
        Ok(bytemuck::pod_collect_to_vec(bytes))
    }

    /// Some of its triangles in one version, which numbers corners as the part does.
    fn coarser(&self, triangles: &[u32], kind: Kind, level: usize) -> Vec<u32> {
        let numbers: Vec<[f32; 12]> = (0..self.places.len())
            .map(|it| {
                // Each bone pulls in a direction of its own, so that three numbers tell
                // which bones hold a place, and how much.
                let mut pull = Vec3::ZERO;
                for (&bone, &weight) in self.bones[it].iter().zip(&self.weights[it]) {
                    let turn = f32::from(bone) * 2.4;
                    let up = 1.0 - 2.0 * (f32::from(bone) * 0.618).fract();
                    let flat = (1.0 - up * up).max(0.0).sqrt();
                    pull += weight * Vec3::new(flat * turn.cos(), up, flat * turn.sin());
                }
                let [x, y, z] = self.normals[it];
                // A face keeps its shape when it moves, and all else when it is heavier.
                let [shut, open, ..] = self.rows[self.moves[it] as usize].map(|it| Vec3::new(it[0], it[1], it[2]));
                let [a, b, c] = (self.heavier[it] + shut + open).to_array();
                [x, y, z, self.uv[it].x, self.uv[it].y, pull.x, pull.y, pull.z, a, b, c, self.open[it]]
            })
            .collect();
        let places: Vec<[f32; 3]> = self.places.iter().map(|it| it.to_array()).collect();
        let size = meshopt::simplify_scale_decoder(&places).max(1e-6);
        let [metres, facing, pixels, share] = MAY_BE_OFF[level];
        let options = SimplifyOptions::Prune | if level > 1 { SimplifyOptions::Permissive } else { SimplifyOptions::None };
        let most = MOST.iter().find(|it| it.0 == kind).map_or(usize::MAX, |it| it.1[level]);
        if most == usize::MAX {
            return triangles.to_vec();
        }
        let simplified = |corners: &[u32], locks: &[bool], target: usize, larger: f32| {
            let error = metres * larger / size;
            let [facing, uv, pull, heavier, open] = [facing, pixels / SIDE as f32, share, 3.0 * metres, 2.0 * facing].map(|it| error / (it * larger));
            let uv = if self.header.size == [0; 2] { 0.0 } else { uv };
            let weights = [facing, facing, facing, uv, uv, pull, pull, pull, heavier, heavier, heavier, open];
            meshopt::simplify_with_attributes_and_locks_decoder(
                corners,
                &places,
                numbers.as_flattened(),
                &weights,
                size_of::<[f32; 12]>(),
                locks,
                target,
                error,
                options,
                None,
            )
        };
        let area = |corners: &[u32]| -> f32 {
            let of = |it: &[u32]| {
                let [a, b, c] = [it[0], it[1], it[2]].map(|it| self.places[it as usize]);
                (b - a).cross(c - a).length()
            };
            corners.chunks_exact(3).map(of).sum()
        };
        // As few as may be without anybody seeing it, and if those are still too many,
        // then so many.
        let fewer = |corners: &[u32], locks: &[bool], enough: usize, most: usize| {
            let mut result = simplified(corners, locks, 3 * enough, 1.0);
            for larger in [2.0, 4.0, 8.0, 16.0] {
                if result.len() <= 3 * most {
                    break;
                }
                let next = simplified(corners, locks, 3 * most, larger);
                // Pieces that are smaller than what it may be off are dropped, and in the end
                // that is a whole head. And hair of many pieces hardly gets any less, only worse.
                let is_no_help = next.len() > 6 * most && 20 * next.len() > 19 * result.len();
                if is_no_help || area(&next) < KEEPS * area(corners) {
                    break;
                }
                result = next;
            }
            result
        };
        let mut result = if matches!(kind, Kind::Head | Kind::Fine) {
            // First the face, and then the hair around it.
            let rest: Vec<bool> = self.face.iter().map(|it| !it).collect();
            let count = triangles.chunks_exact(3).filter(|it| it.iter().all(|&it| self.face[it as usize])).count();
            let faces = if kind == Kind::Fine { FINE_FACES } else { FACES };
            let with_face = triangles.len() / 3 - count.saturating_sub(faces[level]);
            fewer(&fewer(triangles, &rest, with_face, with_face), &self.face, 0, most)
        } else {
            fewer(triangles, &vec![false; places.len()], 0, most)
        };
        // What is so many pieces cannot get any fewer without falling apart. That is right for a
        // hat in the street, but nobody of the story, who is there only once, may lose their face.
        if kind != Kind::Fine && result.len() > 4 * most {
            result = meshopt::simplify_sloppy_decoder(&result, &places, 3 * most, 0.05, None);
        }
        result
    }

    /// The same for the head of somebody in the story, whose eyes may never go, and whose teeth
    /// and lashes are only seen from close by.
    fn coarser_fine(&self, level: usize) -> Vec<u32> {
        if level == 0 {
            return self.corners.clone();
        }
        let of = |wanted: &[u8]| -> Vec<u32> {
            let own = self.corners.chunks_exact(3).filter(|it| wanted.contains(&self.stuff[it[0] as usize]));
            own.flatten().copied().collect()
        };
        let mut result = self.coarser(&of(&[stuff::FINE, stuff::CAP]), Kind::Fine, level);
        let eyes = of(&[stuff::EYE]);
        if eyes.len() / 3 <= EYES[level] {
            result.extend(eyes);
        } else {
            let places: Vec<[f32; 3]> = self.places.iter().map(|it| it.to_array()).collect();
            result.extend(meshopt::simplify_decoder(&eyes, &places, 3 * EYES[level], 1.0, SimplifyOptions::None, None));
        }
        for (kind, last) in SEEN_UNTIL {
            if level <= last {
                result.extend(of(&[kind]));
            }
        }
        result
    }

    /// Turns those triangles around again that a coarser version has folded over: they look
    /// away from where the surface at all of their corners faces, and would be lit from there.
    fn turned_out(&self, mut triangles: Vec<u32>) -> Vec<u32> {
        for it in triangles.chunks_exact_mut(3) {
            let [a, b, c] = [it[0], it[1], it[2]].map(|it| self.places[it as usize]);
            let faces = (b - a).cross(c - a).normalize_or_zero();
            if it.iter().all(|&it| faces.dot(Vec3::from(self.normals[it as usize])) < -0.1) {
                it.swap(1, 2);
            }
        }
        triangles
    }

    /// How the picture lies on the skin around a place, which all belongs to one piece of it.
    fn around(&self, middle: Vec3) -> Result<Flat, String> {
        let wrong = |what: &str| format!("{}: {what}", self.path.display());
        // Only what hangs together with the closest corner has its place beside it in the picture.
        let closest = (0..self.places.len()).min_by(|&a, &b| self.places[a].distance_squared(middle).total_cmp(&self.places[b].distance_squared(middle)));
        let mut own = vec![false; self.places.len()];
        own[closest.ok_or_else(|| wrong("it has no corners"))?] = true;
        loop {
            let mut grows = false;
            for it in self.corners.chunks_exact(3) {
                let known = it.iter().filter(|&&it| own[it as usize]).count();
                if known == 1 || known == 2 {
                    it.iter().for_each(|&it| own[it as usize] = true);
                    grows = true;
                }
            }
            if !grows {
                break;
            }
        }
        // The plane that comes closest to it, most of all right above the place.
        let near = |it: usize| {
            let off = self.places[it] - middle;
            let much = (-(off.x / 0.013).powi(2) - ((off.y - 0.009) / 0.006).powi(2)).exp();
            (own[it] && off.z.abs() < 0.03 && much > 1e-3).then_some((it, off.truncate().extend(1.0), much))
        };
        let (mut squares, mut first, mut second) = (Mat3::ZERO, Vec3::ZERO, Vec3::ZERO);
        for (it, off, much) in (0..self.places.len()).filter_map(near) {
            squares += much * Mat3::from_cols(off * off.x, off * off.y, off * off.z);
            first += much * self.uv[it].x * off;
            second += much * self.uv[it].y * off;
        }
        if squares.determinant().abs() < 1e-14 {
            return Err(wrong("there is too little skin around an eye"));
        }
        let back = squares.inverse();
        Ok(Flat { u: back * first, v: back * second })
    }

    /// A corner as the GPU reads it.
    fn packed(&self, index: usize) -> Corner {
        let signed = |value: f32| (value.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let whole = |value: f32| (value.clamp(0.0, 1.0) * 65535.0).round() as u16;
        let [x, y, z] = Vec3::from(self.normals[index]).normalize_or(Vec3::Y).to_array().map(signed);
        let kind = self.stuff[index];
        let share = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let look = match kind {
            // Some of what they wear is of rubber.
            stuff::WOVEN | stuff::HAND => [self.layer as u8, share(self.header.shines.max(self.wet[index])), 0, kind],
            stuff::FINE.. => {
                let [low, high, ..] = self.moves[index].to_le_bytes();
                [share(self.wet[index]), low, high, kind]
            }
            _ => [self.layer as u8, 0, 0, kind],
        };
        Corner {
            position: self.places[index].to_array(),
            normal: [x, y, z, signed(self.open[index])],
            uv: self.uv[index].to_array().map(whole),
            bones: self.bones[index],
            weights: shares(self.weights[index]),
            look,
            heavier: (self.heavier[index] / MOST_HEAVIER).to_array().map(signed),
            off: signed(self.off[index] / MOST_OFF),
        }
    }
}

/// All corners and indices that the pack will hold.
#[derive(Default)]
struct Heap {
    corners: Vec<Corner>,
    indices: Vec<u16>,
}

/// A part whose corners are in the heap, with the triangles of all its versions.
struct Laid {
    first: u32,
    levels: Vec<Vec<u16>>,
    /// Which corner of the part each of its corners in the heap is.
    from: Vec<u32>,
}

impl Heap {
    /// Takes the corners of a part in that some version uses, in the order of their use.
    fn lay(&mut self, part: &Part, kind: Kind) -> Result<Laid, String> {
        let first = self.corners.len() as u32;
        let count = part.places.len();
        let (mut number, mut from) = (vec![u32::MAX; count], Vec::new());
        let mut levels = Vec::new();
        for level in 0..LEVELS {
            let own = if kind == Kind::Fine { part.coarser_fine(level) } else { part.coarser(&part.corners, kind, level) };
            let order = meshopt::optimize_vertex_cache(&part.turned_out(own), count);
            let mut own = Vec::with_capacity(order.len());
            for corner in order {
                let place = &mut number[corner as usize];
                if *place == u32::MAX {
                    *place = from.len() as u32;
                    from.push(corner);
                    self.corners.push(part.packed(corner as usize));
                }
                own.push(u16::try_from(*place).map_err(|_| format!("{} has too many corners", part.header.name))?);
            }
            levels.push(own);
        }
        Ok(Laid { first, levels, from })
    }

    /// Notes which triangles of something are drawn: `seen` says for a version and the
    /// three corners of one whether anybody can see it.
    fn piece(&mut self, laid: &Laid, seen: impl Fn(usize, [usize; 3]) -> bool) -> Piece {
        let mut levels = Vec::new();
        for (level, own) in laid.levels.iter().enumerate() {
            let start = self.indices.len() as u32;
            for it in own.chunks_exact(3) {
                if seen(level, [it[0], it[1], it[2]].map(|it| laid.from[usize::from(it)] as usize)) {
                    self.indices.extend(it);
                }
            }
            levels.push([start, self.indices.len() as u32]);
        }
        Piece { corners: laid.first, levels }
    }
}

/// The skin that everybody of a sex shares, as a net of places.
struct Skin {
    part: Part,
    all: Vec<Vec3>,
    /// The neighbours of each place, and how far they are.
    beside: Vec<Vec<(u32, f32)>>,
    /// Which place each corner of the part is at.
    place: Vec<u32>,
    /// Places on arms and hands.
    arms: Vec<bool>,
    /// The places in the order of their height.
    order: Vec<u32>,
}

impl Skin {
    fn new(part: Part) -> Result<Self, String> {
        let all: Vec<Vec3> = part.list("all")?;
        let faces: Vec<u32> = part.list("faces")?;
        let place: Vec<u32> = part.list("place")?;
        let mut beside = vec![Vec::new(); all.len()];
        for it in faces.chunks_exact(3) {
            for (a, b) in [(it[0], it[1]), (it[1], it[2]), (it[2], it[0])] {
                let far = all[a as usize].distance(all[b as usize]);
                beside[a as usize].push((b, far));
                beside[b as usize].push((a, far));
            }
        }
        let arm: Vec<usize> = (0..part.header.bones.len())
            .filter(|&it| ["Arm", "Hand", "Fingers", "Tips"].iter().any(|name| part.header.bones[it].name.contains(name)))
            .collect();
        let mut arms = vec![false; all.len()];
        for (corner, &at) in place.iter().enumerate() {
            let own = part.bones[corner].iter().zip(&part.weights[corner]).filter(|(bone, _)| arm.contains(&usize::from(**bone)));
            arms[at as usize] = own.map(|it| it.1).sum::<f32>() > 0.5;
        }
        let mut order: Vec<u32> = (0..all.len() as u32).collect();
        order.sort_by(|&a, &b| all[a as usize].y.total_cmp(&all[b as usize].y));
        Ok(Self { part, all, beside, place, arms, order })
    }

    /// Whether a triangle belongs to the feet, which come with the shoes.
    fn is_foot(&self, places: [usize; 3]) -> bool {
        places.iter().all(|&it| self.all[it].y < ANKLE)
    }

    fn joint(&self, name: &str) -> Vec3 {
        self.part.header.bones.iter().find(|it| it.name == name).map_or(Vec3::ZERO, |it| it.at)
    }

    /// The part for somebody in the story, whose nape comes in further than the skin of the body
    /// does: there that ends deeper, so that nothing of it stands up behind the neck.
    fn with_low_nape(&self) -> Result<Part, String> {
        let mut part = Part::read(&self.part.path)?;
        part.stuff.fill(stuff::SKIN);
        let (low, high) = (self.joint("Neck"), self.joint("Head"));
        let way = (high - low).normalize_or(Vec3::Y);
        for (place, normal) in part.places.iter_mut().zip(&part.normals) {
            let off = *place - low.lerp(high, NECK_CUT);
            if off.dot(way) > NECK_ENDS && off.length() < 0.15 {
                let behind = ((low.z + 0.012 - place.z) / 0.020).clamp(0.0, 1.0);
                *place -= (0.002 + 0.008 * behind) * Vec3::from(*normal);
            }
        }
        Ok(part)
    }

    /// Whether a place lies on an arm, below where the people of the story have their own.
    fn is_low_arm(&self, at: usize) -> bool {
        let (shoulder, elbow) = (self.joint("LeftArm"), self.joint("LeftForeArm"));
        let off = self.all[at].with_x(self.all[at].x.abs()) - shoulder;
        self.arms[at] && off.dot(elbow - shoulder) > ARMLESS * shoulder.distance_squared(elbow)
    }

    /// Places on the upper arms that somebody's own arms leave out: those end further down on the inside than on
    /// the outside. Whoever has no sleeves shows that as soon as an arm is lifted.
    fn left_bare(&self, own: &Part) -> Vec<bool> {
        let (shoulder, elbow) = (self.joint("LeftArm"), self.joint("LeftForeArm"));
        let way = elbow - shoulder;
        let is_bare = |at: Vec3| {
            let side = Vec3::new(at.x.signum(), 1.0, 1.0);
            let share = (at * side - shoulder).dot(way) / way.length_squared();
            // Seen from the middle of the arm.
            let from = (shoulder + share * way) * side;
            let ray = (at - from).normalize_or(Vec3::Y);
            let is_hit = |it: &[u32]| {
                let [a, b, c] = [it[0], it[1], it[2]].map(|it| own.places[it as usize] - from);
                let (one, two) = (b - a, c - a);
                let across = ray.cross(two);
                let turn = one.dot(across);
                let over = one.cross(a);
                let (u, v, far) = (-a.dot(across) / turn, ray.dot(over) / turn, two.dot(over) / turn);
                a.length_squared() < 0.0225 && turn.abs() > 1e-12 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..0.11).contains(&far)
            };
            share < 0.75 && !own.corners.chunks_exact(3).any(is_hit)
        };
        self.all.iter().enumerate().map(|(it, at)| self.is_low_arm(it) && is_bare(*at)).collect()
    }

    /// How far each place is from the closest one that is not `covered`, along the skin.
    fn inside(&self, covered: &[bool]) -> Vec<f32> {
        let mut far: Vec<f32> = covered.iter().map(|&it| if it { f32::MAX } else { 0.0 }).collect();
        // Micrometres, because whole numbers have an order.
        let mut next: BinaryHeap<(Reverse<u32>, u32)> = BinaryHeap::new();
        for (index, own) in self.beside.iter().enumerate() {
            if !covered[index] && own.iter().any(|it| covered[it.0 as usize]) {
                next.push((Reverse(0), index as u32));
            }
        }
        while let Some((Reverse(at), index)) = next.pop() {
            let at = at as f32 * 1e-6;
            if at > far[index as usize] + 2e-6 {
                continue;
            }
            for &(other, step) in &self.beside[index as usize] {
                let there = at + step;
                if there < far[other as usize] {
                    far[other as usize] = there;
                    next.push((Reverse((there * 1e6) as u32), other));
                }
            }
        }
        far
    }

    /// The closest place to each of some points, none of them on the arms if so wished.
    fn closest(&self, points: &[Vec3], arms: bool) -> Vec<u32> {
        let find = |&point: &Vec3| {
            let middle = self.order.partition_point(|&it| self.all[it as usize].y < point.y);
            let (mut best, mut far) = (0, f32::MAX);
            let (mut low, mut high) = (middle, middle);
            loop {
                let mut on = false;
                for index in [low.checked_sub(1), (high < self.order.len()).then_some(high)].into_iter().flatten() {
                    let it = self.order[index];
                    let at = self.all[it as usize];
                    if (at.y - point.y).powi(2) >= far {
                        continue;
                    }
                    on = true;
                    if (arms || !self.arms[it as usize]) && at.distance_squared(point) < far {
                        (best, far) = (it, at.distance_squared(point));
                    }
                }
                if !on {
                    return best;
                }
                (low, high) = (low.saturating_sub(1), (high + 1).min(self.order.len()));
            }
        };
        points.iter().map(find).collect()
    }
}

/// Something that is worn, with how far it stands off each place of the skin, below
/// nothing where it does not cover it.
struct Worn {
    part: Part,
    laid: Laid,
    high: Vec<f32>,
    /// Which place of the skin is closest to each of its corners.
    place: Vec<u32>,
}

/// Packs all the parts of a folder.
pub fn prepare(from: &Path, to: &Path, pictures: Option<&Path>, tell: impl Fn(&str)) -> Result<(), String> {
    let problem = |error: std::io::Error| format!("{}: {error}", from.display());
    let mut files: Vec<PathBuf> = Vec::new();
    for it in std::fs::read_dir(from).map_err(problem)? {
        let path = it.map_err(problem)?.path();
        if path.extension().is_some_and(|it| it == "part") {
            files.push(path);
        }
    }
    files.sort();
    let mut parts = Vec::new();
    for path in &files {
        parts.push(Part::read(path)?);
    }
    let of = |parts: &mut Vec<Part>, kinds: &[&str]| -> Vec<Part> {
        let (own, rest) = std::mem::take(parts).into_iter().partition(|it| kinds.contains(&it.header.kind.as_str()));
        *parts = rest;
        own
    };
    let mut skins = Vec::new();
    for sex in [Sex::Male, Sex::Female] {
        let index = parts.iter().position(|it| it.header.kind == "body" && it.header.sex == sex);
        let mut part = parts.swap_remove(index.ok_or("a body is missing")?);
        part.stuff.fill(stuff::SKIN);
        skins.push(Skin::new(part)?);
    }
    let mut heads = of(&mut parts, &["head"]);
    let mut cast = of(&mut parts, &["cast"]);
    let mut capped = of(&mut parts, &["capped"]);
    let mut hands = of(&mut parts, &["hands"]);
    let mut chests = of(&mut parts, &["chest"]);
    let mut garments = of(&mut parts, &["top", "below", "whole"]);
    let shoes = of(&mut parts, &["shoes"]);
    let by_name = |a: &Part, b: &Part| a.header.name.cmp(&b.header.name);
    heads.sort_by(by_name);
    garments.sort_by_key(|it| (mix::turn(&it.header.name), it.header.name.clone()));
    // The people of the story come last, and behind them the police, who have heads like people in
    // the streets, but only as much hair as there is room for below their caps.
    cast.sort_by(by_name);
    capped.sort_by(by_name);
    let known = heads.len()..heads.len() + cast.len();
    heads.append(&mut cast);
    heads.append(&mut capped);

    // Pictures: one for everybody's head and skin, and for clothes a whole one or half.
    let mut sheets: Vec<Image> = Vec::new();
    for (index, part) in heads.iter_mut().enumerate() {
        part.layer = sheets.len() as u32;
        if !known.contains(&index) {
            part.stuff.fill(stuff::HEAD);
        }
        sheets.push(picture(&part.path, "", [SIDE, SIDE])?);
    }
    let mut free = None;
    // What only the people of the story wear has its pictures behind those of their heads.
    let mut fine: Vec<PathBuf> = heads[known.clone()].iter().map(|it| it.path.clone()).collect();
    for part in &mut garments {
        part.stuff.fill(if part.header.kind == "below" { stuff::BELOW } else { stuff::TOP });
        let size = part.header.size;
        if size == [FINE_SIDE, FINE_SIDE / 2] {
            part.stuff.fill(stuff::WOVEN);
            part.layer = fine.len() as u32;
            fine.push(part.path.clone());
            continue;
        }
        let image = picture(&part.path, "", size)?;
        if size == [SIDE, SIDE] {
            part.layer = sheets.len() as u32;
            sheets.push(image);
            continue;
        }
        if size != [SIDE, SIDE / 2] {
            return Err(format!("the picture of {} has an odd size", part.header.name));
        }
        let below = free.is_some();
        let layer = free.take().unwrap_or_else(|| {
            sheets.push(Image { width: SIDE, height: SIDE, pixels: [image.pixels.clone(), image.pixels.clone()].concat() });
            free = Some(sheets.len() - 1);
            sheets.len() - 1
        });
        if below {
            sheets[layer].pixels.splice(image.pixels.len().., image.pixels.iter().copied());
        }
        part.layer = layer as u32;
        part.uv.iter_mut().for_each(|it| it.y = 0.5 * it.y + if below { 0.5 } else { 0.0 });
    }
    for part in hands.iter_mut().chain(&mut chests) {
        part.stuff.fill(stuff::HAND);
        part.layer = fine.len() as u32;
        fine.push(part.path.clone());
    }
    if sheets.len().max(fine.len()) > 255 {
        return Err("there are too many pictures".into());
    }

    let mut heap = Heap::default();
    let count = |laid: &Laid| laid.levels.iter().map(|it| (it.len() / 3).to_string()).collect::<Vec<_>>().join(", ");
    let mut bodies = Vec::new();
    let mut own_bodies = Vec::new();
    for skin in &skins {
        let laid = heap.lay(&skin.part, Kind::Body)?;
        tell(&format!("body: {} triangles, {} corners", count(&laid), laid.from.len()));
        bodies.push(laid);
        own_bodies.push(heap.lay(&skin.with_low_nape()?, Kind::Body)?);
    }
    let mut own_chests = Vec::new();
    for part in chests {
        let laid = heap.lay(&part, Kind::Chest)?;
        tell(&format!("chest of {}: {} triangles, {} corners", part.header.name, count(&laid), laid.from.len()));
        let piece = heap.piece(&laid, |_, _| true);
        own_chests.push((part, piece));
    }
    let sexed = |sex: Sex| usize::from(sex == Sex::Female);

    let mut wardrobe_heads = Vec::new();
    let mut moves: Vec<Moves> = Vec::new();
    for (index, part) in heads.iter().enumerate() {
        let laid = heap.lay(part, if known.contains(&index) { Kind::Fine } else { Kind::Head })?;
        tell(&format!("{}: {} triangles, {} corners", part.header.name, count(&laid), laid.from.len()));
        let header = &part.header;
        let [left, right] = header.eyes[..] else { return Err(format!("{} lacks eyes", header.name)) };
        let fine = known.contains(&index).then(|| (index - known.start) as u32).map(|layer| {
            let &[a, b] = &header.balls[..] else { return Err(format!("{} lacks eyeballs", header.name)) };
            Ok(Fine { layer, first: moves.len() as u32, balls: [a, b], nose: header.nose, nape: header.nape, iris: header.iris })
        });
        let fine = fine.transpose()?;
        moves.extend(fine.iter().flat_map(|_| &part.rows).map(row));
        let lids = if fine.is_some() { [Flat::default(); 2] } else { [part.around(left)?, part.around(right)?] };
        let hands = match hands.iter().find(|it| fine.is_some() && it.header.name == header.name) {
            Some(own) => {
                let laid = heap.lay(own, Kind::Hands)?;
                tell(&format!("hands of {}: {} triangles, {} corners", header.name, count(&laid), laid.from.len()));
                let joints: Vec<Vec3> = own.header.bones.iter().map(|it| it.at).collect();
                if joints.len() + 2 != FINGER_BONES {
                    return Err(format!("the hands of {} have odd fingers", header.name));
                }
                Some(Hands { piece: heap.piece(&laid, |_, _| true), joints })
            }
            None => None,
        };
        wardrobe_heads.push(Head {
            name: header.name.clone(),
            sex: header.sex,
            piece: heap.piece(&laid, |_, _| true),
            layer: part.layer,
            tall: header.tall,
            swing: header.bones.first().map_or(Vec3::ZERO, |it| it.at),
            eyes: [left, right],
            mouth: header.mouth.with_x(0.5 * header.mouth.x + 0.25 * (left.x + right.x)),
            lids,
            fine,
            hands,
            hair: header.hair,
            skin: header.skin,
        });
    }

    let mut worn = Vec::new();
    let mut wardrobe_garments = Vec::new();
    for part in garments {
        // Fewer triangles would bend letters, and tear holes into collars.
        let name = &part.header.name;
        let is_close = part.stuff.first() == Some(&stuff::WOVEN) || mix::is_worn_by_cast(name);
        let kind = match part.header.kind.as_str() {
            // There are many of those who sing, and one of each of those who dance.
            _ if name == SINGS => Kind::Garment,
            _ if mix::is_of_show(name) => Kind::Costume,
            "whole" => Kind::Whole,
            _ if is_close => Kind::Woven,
            _ => Kind::Garment,
        };
        let laid = heap.lay(&part, kind)?;
        tell(&format!("{}: {} triangles, {} corners", part.header.name, count(&laid), laid.from.len()));
        let skin = &skins[sexed(part.header.sex)];
        let ribs = part.header.bones.iter().skip(1).map(|it| Rib {
            name: it.name.clone(),
            parent: it.parent.clone(),
            at: it.at,
            heavier: heavier_at(&part, it.at),
        });
        wardrobe_garments.push(Garment {
            name: part.header.name.clone(),
            sex: part.header.sex,
            piece: heap.piece(&laid, |_, _| true),
            fabric: part.header.fabric,
            dyed: part.header.dyed,
            skirt: part.header.skirt,
            ribs: ribs.collect(),
        });
        let place = skin.closest(&part.places, part.header.kind != "below");
        worn.push(Worn { high: part.list("high")?, laid, place, part });
    }

    let mut wardrobe_shoes = Vec::new();
    for part in &shoes {
        let sex = part.header.sex;
        let (skin, body) = (&skins[sexed(sex)], &bodies[sexed(sex)]);
        let mut dressed = Part::read(&part.path)?;
        dressed.stuff.iter_mut().for_each(|it| *it += stuff::SHOE);
        let laid = heap.lay(&dressed, Kind::Shoes)?;
        let covered: Vec<bool> = part.list::<f32>("high")?.iter().map(|&it| it >= 0.0).collect();
        let deep = skin.inside(&covered);
        wardrobe_shoes.push(Shoes {
            sex,
            feet: part.header.feet.ok_or("shoes don't say which they are")?,
            piece: heap.piece(&laid, |_, _| true),
            skin: heap.piece(body, |level, it| {
                let at = it.map(|it| skin.place[it] as usize);
                skin.is_foot(at) && at.iter().any(|&it| !covered[it] || deep[it] <= DEEP[level][0].min(0.010))
            }),
            lift: part.header.lift,
        });
    }
    for sex in [Sex::Male, Sex::Female] {
        let (skin, body) = (&skins[sexed(sex)], &bodies[sexed(sex)]);
        let nothing = Piece { corners: 0, levels: vec![[0, 0]; LEVELS] };
        let bare = heap.piece(body, |_, it| skin.is_foot(it.map(|it| skin.place[it] as usize)));
        wardrobe_shoes.push(Shoes { sex, feet: Feet::Own, piece: nothing.clone(), skin: nothing.clone(), lift: 0.0 });
        wardrobe_shoes.push(Shoes { sex, feet: Feet::Bare, piece: nothing, skin: bare, lift: 0.0 });
    }

    let mut attires = Vec::new();
    let turn = |it: &(Option<usize>, Option<usize>)| [it.0, it.1].into_iter().flatten().map(|it| mix::turn(&worn[it].part.header.name)).max();
    for (comes, sex) in (0..=2).flat_map(|it| [(it, Sex::Male), (it, Sex::Female)]) {
        let skin = &skins[sexed(sex)];
        for (top, below) in together(&worn, sex).into_iter().filter(|it| turn(it) == Some(comes)) {
            let bodies = [&bodies[sexed(sex)], &own_bodies[sexed(sex)]];
            attires.push(attire(&mut heap, skin, bodies, &worn, (&own_chests, &hands), sex, (top, below)));
        }
    }
    tell(&format!(
        "{} heads, {} attires: {} corners, {} indices, {} pictures",
        wardrobe_heads.len(),
        attires.len(),
        heap.corners.len(),
        heap.indices.len(),
        sheets.len()
    ));

    let bodies: Vec<Body> = skins.iter().map(|it| body(&it.part)).collect::<Result<_, _>>()?;
    let bodies = <[Body; 2]>::try_from(bodies).map_err(|_| "there are not two bodies")?;
    let wardrobe = Wardrobe { bodies, heads: wardrobe_heads, garments: wardrobe_garments, shoes: wardrobe_shoes, attires };
    if heap.indices.len() % 2 == 1 {
        heap.indices.push(0);
    }
    let mut writer = PackWriter::create(to)?;
    let corners = writer.add(bytemuck::cast_slice(&heap.corners))?;
    let indices = writer.add(bytemuck::cast_slice(&heap.indices))?;
    let mut blocks = Vec::new();
    for (index, sheet) in sheets.iter().enumerate() {
        if let Some(folder) = pictures {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            sheet.write_for_viewing(&folder.join(format!("person-{index}.png")))?;
        }
        blocks.push(writer.add(&compressed(sheet.clone(), Content::Colour, Format::Colour))?);
    }
    let mut pairs = Vec::new();
    for path in &fine {
        let mut add = |kind: &str, content: Content, format: Format| {
            let image = picture(path, kind, [FINE_SIDE, FINE_SIDE / 2])?;
            writer.add(&compressed(image, content, format))
        };
        pairs.push([add("-colour", Content::Colour, Format::Colour)?, add("-bumps", Content::Normal, Format::Pair)?]);
    }
    let moves = (!moves.is_empty()).then(|| writer.add(bytemuck::cast_slice(&moves))).transpose()?;
    writer.finish(About { wardrobe, corners, indices, pictures: blocks, moves, fine: pairs })
}

/// A picture with all its smaller versions, compressed. That takes minutes for everybody together, so whoever
/// packs again and again can name a folder in `STUDIO_PICTURES`: what is there already is not done once more.
fn compressed(image: Image, content: Content, format: Format) -> Vec<u8> {
    let kept = std::env::var_os("STUDIO_PICTURES").map(|folder| {
        let mut key = DefaultHasher::new();
        (image.width, content as u8, format as u8).hash(&mut key);
        key.write(bytemuck::cast_slice(&image.pixels));
        PathBuf::from(folder).join(format!("{:016x}", key.finish()))
    });
    if let Some(bytes) = kept.as_ref().and_then(|it| std::fs::read(it).ok()) {
        return bytes;
    }
    let bytes: Vec<u8> = image.levels(content).iter().flat_map(|it| compress(it, format)).collect();
    if let Some(path) = kept {
        // Whatever goes wrong here only costs time later. A file that is there is always whole.
        let half = path.with_extension("half");
        _ = path.parent().map(std::fs::create_dir_all);
        _ = std::fs::write(&half, &bytes).and_then(|()| std::fs::rename(half, path));
    }
    bytes
}

/// How a corner of a fine head moves, as the GPU reads it.
fn row(shapes: &[[f32; 6]; SHAPES]) -> Moves {
    shapes.map(|it| {
        let mut index = 0;
        it.map(|value| {
            index += 1;
            let share = if index <= 3 { value / MOST_MOVED } else { 0.5 * value };
            (share.clamp(-1.0, 1.0) * 32767.0).round() as i16
        })
    })
}

/// The picture of the part in a file. `kind` is what its name has after that of the part.
fn picture(part: &Path, kind: &str, [width, height]: [u32; 2]) -> Result<Image, String> {
    let name = part.file_stem().unwrap_or_default().to_string_lossy();
    let image = Image::read(&part.with_file_name(format!("{name}{kind}.png")))?;
    if (image.width, image.height) != (width, height) {
        return Err(format!("the picture of {name} is not {width} by {height} pixels large"));
    }
    Ok(image)
}

/// The bones of a body.
fn body(part: &Part) -> Result<Body, String> {
    let header = &part.header;
    let mut bones: Vec<Bone> = Vec::new();
    for it in &header.bones {
        let parent = bones.iter().position(|other| other.name == it.parent);
        if parent.is_none() != it.parent.is_empty() {
            return Err(format!("{} hangs on nothing", it.name));
        }
        bones.push(Bone { name: it.name.clone(), parent, at: it.at });
    }
    Ok(Body { sex: header.sex, bones, tall: header.tall, thigh: header.thigh, shin: header.shin, wide: header.wide })
}

/// Where something goes around a place when somebody is heavier.
fn heavier_at(part: &Part, at: Vec3) -> Vec3 {
    let closest = (0..part.places.len()).min_by(|&a, &b| part.places[a].distance_squared(at).total_cmp(&part.places[b].distance_squared(at)));
    closest.map_or(Vec3::ZERO, |it| part.heavier[it])
}

/// Which garments one can wear together: tops with trousers, and all the rest alone.
fn together(worn: &[Worn], sex: Sex) -> Vec<(Option<usize>, Option<usize>)> {
    let of = |kind: &str| -> Vec<usize> {
        (0..worn.len()).filter(|&it| worn[it].part.header.sex == sex && worn[it].part.header.kind == kind).collect()
    };
    let is_swimwear = |it: usize| worn[it].part.header.name.contains("bikini");
    let mut result = Vec::new();
    for &top in &of("top") {
        for &below in &of("below") {
            let names = [top, below].map(|it| worn[it].part.header.name.trim_end_matches(['0', '1', '-']));
            if (is_swimwear(top) || is_swimwear(below)) && names[0] != names[1] {
                continue;
            }
            if !mix::go_together([top, below].map(|it| worn[it].part.header.name.as_str())) {
                continue;
            }
            result.push((Some(top), Some(below)));
        }
    }
    result.extend(of("whole").into_iter().map(|it| (Some(it), None)));
    // At the beach men go without, and those who sing for the fire dance.
    let shorts = of("below").into_iter().filter(|&it| ["m-board-shorts", SINGS].contains(&worn[it].part.header.name.as_str()));
    result.extend(shorts.map(|it| (None, Some(it))));
    result
}

/// Dresses a body: finds out what of it, and of what is worn below, nobody can see. The second
/// body is the one that people of the story have.
fn attire(
    heap: &mut Heap,
    skin: &Skin,
    [body, own_body]: [&Laid; 2],
    worn: &[Worn],
    (chests, hands): (&[(Part, Piece)], &[Part]),
    sex: Sex,
    (top, below): (Option<usize>, Option<usize>),
) -> Attire {
    let places = skin.all.len();
    let [over, under] = [top, below].map(|it| it.map(|it| &worn[it]));
    let covers = |it: Option<&Worn>| -> Vec<bool> { it.map_or_else(|| vec![false; places], |it| it.high.iter().map(|&it| it >= 0.0).collect()) };
    let (mut above, legs) = (covers(over), covers(under));
    // Without sleeves it hangs beside the arms, and one sees all of them when they are lifted.
    let no_sleeves = over.is_some_and(|over| over.part.header.name == "m-undershirt");
    if no_sleeves {
        above.iter_mut().zip(&skin.arms).for_each(|(it, arm)| *it &= !arm);
    }
    let any: Vec<bool> = above.iter().zip(&legs).map(|(a, b)| *a || *b).collect();
    let high = |it: Option<&Worn>, at: usize| it.map_or(0.0, |it| it.high[at].max(0.0));
    let gone = skin.inside(&any);
    let is_seen = |level: usize, at: [usize; 3]| {
        let [least, more] = DEEP[level];
        let is_deep = |at: usize| any[at] && gone[at] > least + more * high(over, at).max(high(under, at));
        !skin.is_foot(at) && !at.into_iter().all(is_deep)
    };
    let places_of = |it: [usize; 3]| it.map(|it| skin.place[it] as usize);
    let seen = heap.piece(body, |level, it| is_seen(level, places_of(it)));
    let wearer = over.zip(under).and_then(|(over, under)| mix::wearer([over, under].map(|it| it.part.header.name.as_str())));
    let own_arms = wearer.filter(|_| no_sleeves).and_then(|name| hands.iter().find(|it| it.header.name == name));
    let left_bare = own_arms.map_or_else(|| vec![false; places], |it| skin.left_bare(it));
    let chest = chests.iter().find(|(it, _)| over.is_some_and(|over| over.part.header.name == it.header.shirt));
    let hides = chest.map_or(&[][..], |(it, _)| &it.header.hides);
    let hidden: Vec<bool> = skin.all.iter().map(|at| hides.iter().any(|it| it.distance(*at) < 0.003)).collect();
    // Up to where clothes cover a trunk, or from where on, without the few places that stand out.
    let edge = |covered: &[bool], percent: usize| -> Option<f32> {
        let mut heights: Vec<f32> = (0..places).filter(|&it| covered[it] && !skin.arms[it]).map(|it| skin.all[it].y).collect();
        heights.sort_by(f32::total_cmp);
        heights.get(heights.len() * percent / 100).copied()
    };
    let (waist, hem) = (edge(&legs, 97).unwrap_or(1.0), edge(&above, 3).unwrap_or(1.0));
    // Where a shirt gapes below a raised arm, one sees the inside of it, and no skin that would
    // look like a hole in the cloth. What is higher up one sees through its collar. Below sleeves
    // there are the arms that whoever is in the story has of their own.
    let shoulders = skin.part.header.bones.iter().find(|it| it.name == "Spine2").map_or(1.25, |it| it.at.y);
    let cut_out = CUT_OUT.iter().find(|(name, _)| over.is_some_and(|over| over.part.header.name == *name));
    let collar = cut_out.map_or(shoulders + if sex == Sex::Female { 0.08 } else { 0.11 }, |it| it.1);
    let is_lost: Vec<bool> = (0..places)
        .map(|it| hidden[it] || if skin.arms[it] { above[it] } else { (hem + 0.10..collar).contains(&skin.all[it].y) })
        .collect();
    let armless = wearer.map(|_| {
        heap.piece(own_body, |level, it| {
            let at = places_of(it);
            is_seen(level, at) && !at.into_iter().all(|it| skin.is_low_arm(it) && !left_bare[it]) && !at.into_iter().all(|it| is_lost[it])
        })
    });
    let mut shown = [None, None];
    let mut tuck = None;
    // A head and a dress that lie beside each other hide nothing of each other.
    if let (Some(over), Some(under)) = (over.filter(|it| !mix::is_of_show(&it.part.header.name)), under) {
        let name = &over.part.header.name;
        // Women wear most of their tops inside of what is below them, men theirs over it.
        let inside = sex == Sex::Female && !name.contains("bikini") && name != "f-vest-blouse";
        let (cover, hidden) = if inside { (&legs, over) } else { (&above, under) };
        let deep = skin.inside(cover);
        let piece = heap.piece(&hidden.laid, |level, it| {
            // Whatever is worn inside is seen a little further in than skin.
            let is_deep = |at: usize| cover[at] && deep[at] > 0.022 + DEEP[level][0] * 0.5;
            !it.into_iter().all(|it| is_deep(hidden.place[it] as usize))
        });
        shown[usize::from(!inside)] = Some(piece);
        // A belt holds the shirt of the police, so that nothing of it lies inside of anything.
        if !name.contains("bikini") && !mix::is_of_police(name) {
            tuck = Some(Tuck { line: if inside { waist } else { hem }, top: inside });
        }
    }
    // Long hair falls over whatever lies on the shoulders and the upper back.
    let mut thick: Vec<f32> = (0..places).filter(|&it| above[it] && !skin.arms[it] && skin.all[it].y > shoulders).map(|it| high(over, it)).collect();
    thick.sort_by(f32::total_cmp);
    let hands = skin.part.header.bones.iter().find(|it| it.name == "LeftHand").map_or(0.85, |it| it.at.y);
    let wide = [over, under].into_iter().flatten().flat_map(|it| {
        let near = move |&index: &usize| (it.part.places[index].y - hands).abs() < 0.05 && !skin.arms[it.place[index] as usize];
        (0..it.part.places.len()).filter(near).map(|index| it.part.places[index].x.abs())
    });
    let names = [top, below].into_iter().flatten().map(|it| worn[it].part.header.name.as_str());
    let swims = top.is_none() || names.clone().any(|it| SWIMWEAR.contains(&it));
    Attire {
        sex,
        top,
        below,
        skin: seen,
        armless,
        chest: chest.map(|it| it.1.clone()),
        shown,
        tuck,
        thick: thick.get(thick.len() * 85 / 100).copied().unwrap_or(0.0),
        wide: wide.fold(0.0, f32::max).min(0.30),
        swims,
    }
}

/// Weights that add up to exactly 255.
fn shares(weights: [f32; 4]) -> [u8; 4] {
    let sum = weights.iter().sum::<f32>().max(1e-6);
    let mut shares = weights.map(|it| (it / sum * 255.0).round() as i32);
    let most = (0..4).max_by_key(|&it| shares[it]).unwrap_or(0);
    shares[most] += 255 - shares.iter().sum::<i32>();
    shares.map(|it| it.clamp(0, 255) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_always_add_up() {
        for weights in [[1.0, 0.0, 0.0, 0.0], [0.34, 0.33, 0.33, 0.0], [0.251, 0.252, 0.249, 0.248], [0.1, 0.1, 0.1, 0.1]] {
            assert_eq!(shares(weights).iter().map(|&it| u32::from(it)).sum::<u32>(), 255);
        }
    }

    #[test]
    fn everybody_can_wear_everything() {
        let Ok(crowd) = super::super::open(&crate::library_folder().join(super::super::FILE)) else { return };
        let it = &crowd.wardrobe;
        for sex in [Sex::Male, Sex::Female] {
            assert_eq!(it.heads.iter().filter(|it| it.sex == sex && it.fine.is_none() && !super::super::CAST.contains(&it.name.as_str())).count(), 15);
            assert_eq!(it.shoes.iter().filter(|it| it.sex == sex).count(), 5);
        }
        // Without what only people of the story wear.
        let own = |of: Option<usize>| of.is_some_and(|of| mix::OWN.contains(&it.garments[of].name.as_str()));
        let count = |sex| it.attires.iter().filter(|it| it.sex == sex && !own(it.top) && !own(it.below)).count();
        // Fifteen tops with five pairs of trousers, and one without a top.
        assert_eq!(count(Sex::Male), 76);
        // Four tops with four things below, ten that are worn alone, and two bikinis.
        assert_eq!(count(Sex::Female), 28);
        let pieces = (it.heads.iter().map(|it| &it.piece))
            .chain(it.garments.iter().map(|it| &it.piece))
            .chain(it.shoes.iter().flat_map(|it| [&it.piece, &it.skin]))
            .chain(it.attires.iter().flat_map(|it| std::iter::once(&it.skin).chain(it.shown.iter().flatten())));
        for piece in pieces {
            assert_eq!(piece.levels.len(), LEVELS);
            for (level, &[from, to]) in piece.levels.iter().enumerate() {
                let own = &crowd.indices[from as usize..to as usize];
                assert!(own.len() % 3 == 0);
                assert!(own.iter().all(|&it| piece.corners as usize + usize::from(it) < crowd.corners.len()));
                if level > 0 {
                    let [before, end] = piece.levels[level - 1];
                    assert!(to - from <= end - before, "version {level} is not coarser");
                }
            }
        }
        assert_eq!(crowd.pictures.len(), it.heads.iter().map(|it| it.layer as usize + 1).max().unwrap_or(0) + clothes_sheets(&crowd));
    }

    /// How many pictures only show clothes.
    fn clothes_sheets(crowd: &super::super::Crowd) -> usize {
        let layers = crowd.corners.iter().filter(|it| matches!(it.look[3], stuff::TOP | stuff::BELOW)).map(|it| it.look[0]);
        layers.collect::<std::collections::BTreeSet<_>>().len()
    }

    #[test]
    fn looks_are_as_different_as_people() {
        let Ok(wardrobe) = super::super::wardrobe(&crate::library_folder().join(super::super::FILE)) else { return };
        let looks = wardrobe.looks(1);
        assert_eq!(looks, wardrobe.looks(1), "the same seed gives the same people");
        assert_ne!(looks, wardrobe.looks(2));
        assert!(looks.len() > 200, "only {}", looks.len());
        let cast: Vec<&str> = looks.iter().filter_map(|it| it.cast.as_deref()).collect();
        assert_eq!(cast, super::super::CAST, "everybody of the story is there, and only once");
        for it in &looks {
            assert!((1.45..2.15).contains(&it.tall), "{} is {} m tall", it.name, it.tall);
            assert_eq!(wardrobe.heads[it.person].sex, wardrobe.attires[it.attire].sex);
            assert_eq!(it.skirt.map_or(0, |it| 2 * it.ribs) + 27, it.bones.len(), "{}", it.name);
            assert!(it.bones.iter().enumerate().all(|(index, bone)| bone.parent.is_none_or(|parent| parent < index)));
        }
        let mut clothes: Vec<usize> = looks.iter().map(|it| it.attire).collect();
        clothes.sort_unstable();
        clothes.dedup();
        assert!(clothes.len() > 80, "only {} attires are worn", clothes.len());
    }
}
