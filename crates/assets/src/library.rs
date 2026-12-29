//! The plants and rocks that come with the app, packed for the GPU.

use std::fs;
use std::hash::{DefaultHasher, Hasher};
use std::path::{Path, PathBuf};

use glam::{Vec3, vec3};
use serde::{Deserialize, Serialize};

use crate::foliage::{self, levels_with_holes};
use crate::image::linear;
use crate::mesh::{Corner, Detail, Mesh, Skin, smoothstep};
use crate::model::{Material, Model};
use crate::simplify::{coarser, tidy};
use crate::{Content, Format, Image, PackWriter, compress, plants, sheet, sprays};

/// The file in the library that holds them.
pub const FILE: &str = "models.pack";
/// Pixels along each side of the textures, and of the sheets that show plants
/// from all sides.
const TEXTURE: u32 = 2048;
const SHEET: u32 = 1536;
/// Pixels along each side of one of the pictures on a sheet.
pub const PICTURE: u32 = SHEET / sheet::VIEWS as u32;

/// Pixels along each side of a portrait, which shows an asset in the interface.
pub const PORTRAIT: u32 = 128;

/// What the pack says about itself. The first block holds all corners, the
/// second all indices. Then come two for each texture, its colours and its
/// normals, two for each sheet, and one for each portrait.
#[derive(Serialize, Deserialize, Clone)]
pub struct ModelIndex {
    pub textures: Stack,
    pub sheets: Stack,
    pub forms: Vec<Form>,
    /// The assets in the order of their portraits.
    pub portraits: Vec<String>,
}

/// Square pictures of the same size on top of each other.
#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Stack {
    pub side: u32,
    pub levels: u32,
    pub layers: u32,
}

/// One form of a plant or rock.
#[derive(Serialize, Deserialize, Clone)]
pub struct Form {
    /// What it is a form of, such as `coconut_palm`.
    pub asset: String,
    /// The box around it.
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// From fine to coarse.
    pub details: Vec<Span>,
    /// Pictures that stand in for it far away.
    pub sheet: Option<View>,
}

/// Where one version of a form lies in the blocks. Ranges are given as the
/// first index and how many there are.
#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Span {
    pub corner: u32,
    pub solid: [u32; 2],
    pub cutout: [u32; 2],
}

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct View {
    pub layer: u32,
    /// The ball that is in every picture.
    pub centre: [f32; 3],
    pub radius: f32,
}

/// Collects forms and textures until they can be written.
pub struct Baker {
    textures: Vec<[Image; 2]>,
    /// For each texture, whether it has holes.
    holes: Vec<bool>,
    forms: Vec<(String, Vec<Mesh>, bool)>,
    /// Where compressed pictures are kept, because making them takes long.
    cache: Option<PathBuf>,
}

impl Baker {
    pub fn new(cache: Option<&Path>) -> Self {
        Self {
            textures: Vec::new(),
            holes: Vec::new(),
            forms: Vec::new(),
            cache: cache.map(PathBuf::from),
        }
    }

    /// Adds a texture and returns its layer.
    pub fn texture(&mut self, [colours, normals]: [Image; 2], holes: bool) -> u8 {
        self.textures
            .push([colours.fitted(TEXTURE), normals.fitted(TEXTURE)]);
        self.holes.push(holes);
        (self.textures.len() - 1) as u8
    }

    /// Adds a form with its versions from fine to coarse. `far` gives it pictures
    /// to be seen from far away.
    pub fn form(&mut self, asset: &str, details: Vec<Mesh>, far: bool) {
        self.forms.push((asset.into(), details, far));
    }

    /// Adds a material of a model as a texture, and returns how to use it.
    pub fn material(&mut self, material: &Material, glow: f32) -> Skin {
        let plain = |pixel: [u8; 4]| Image {
            width: 4,
            height: 4,
            pixels: vec![pixel; 16],
        };
        let white = [crate::srgb(0.5), crate::srgb(0.5), crate::srgb(0.5), 255];
        let colours = material.colour.clone().unwrap_or_else(|| plain(white));
        let flat = plain([128, 128, 255, 255]);
        let normals = material.normals.clone().unwrap_or(flat);
        Skin {
            layer: self.texture([colours, normals], material.holes),
            glow,
            roughness: material.roughness,
        }
    }

    /// Writes the pack. `pictures` is a folder for copies that people can look at.
    pub fn write(
        self,
        to: &Path,
        pictures: Option<&Path>,
        mut tell: impl FnMut(&str),
    ) -> Result<(), String> {
        let show = |image: &Image, name: String| match pictures {
            Some(folder) => image.write_for_viewing(&folder.join(name)),
            None => Ok(()),
        };
        let mut corners = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        let mut forms = Vec::new();
        let mut sheets = Vec::new();
        let mut portraits: Vec<(String, Image)> = Vec::new();
        let small: Vec<Image> = self
            .textures
            .iter()
            .map(|[colours, _]| colours.fitted(TEXTURE / 4))
            .collect();
        for (asset, details, far) in &self.forms {
            let (low, high) = details[0].bounds();
            let triangles: Vec<usize> = details.iter().map(Mesh::triangles).collect();
            let size = high - low;
            tell(&format!(
                "{asset}: {:.1} m high, {:.1} m wide, {triangles:?} triangles",
                size.y,
                size.x.max(size.z)
            ));
            let spans = details.iter().map(|mesh| {
                let mut range = |list: &[u32]| {
                    let first = indices.len() as u32;
                    indices.extend(list);
                    [first, list.len() as u32]
                };
                let span = Span {
                    corner: corners.len() as u32,
                    solid: range(&mesh.solid),
                    cutout: range(&mesh.cutout),
                };
                corners.extend(mesh.corners.iter().map(Corner::packed));
                span
            });
            let details_spans: Vec<Span> = spans.collect();
            if !portraits.iter().any(|(known, _)| known == asset) {
                let portrait = sheet::portrait(&details[0], &small, PORTRAIT as usize);
                portraits.push((asset.clone(), portrait));
            }
            let view = far.then(|| {
                let made = sheet::sheet(&details[0], &small, SHEET as usize);
                sheets.push(made.images);
                View {
                    layer: sheets.len() as u32 - 1,
                    centre: made.centre.to_array(),
                    radius: made.radius,
                }
            });
            forms.push(Form {
                asset: asset.clone(),
                low: low.to_array(),
                high: high.to_array(),
                details: details_spans,
                sheet: view,
            });
        }

        let mut pack = PackWriter::create(to)?;
        pack.add(bytemuck::cast_slice(&corners))?;
        pack.add(bytemuck::cast_slice(&indices))?;
        let mut used = Vec::new();
        for (index, ([colours, normals], holes)) in
            self.textures.into_iter().zip(&self.holes).enumerate()
        {
            tell(&format!("texture {index}"));
            show(&colours, format!("texture-{index}.png"))?;
            let colours = if *holes {
                levels_with_holes(colours)
            } else {
                colours.levels(Content::Colour)
            };
            pack.add(&squeeze(&self.cache, &colours, Format::Colour, &mut used)?)?;
            let normals = normals.levels(Content::Normal);
            pack.add(&squeeze(&self.cache, &normals, Format::Pair, &mut used)?)?;
        }
        let layers = sheets.len() as u32;
        for (index, [colours, normals]) in sheets.into_iter().enumerate() {
            tell(&format!("pictures from all sides {index}"));
            show(&colours, format!("sheet-{index}.png"))?;
            let mut colours = levels_with_holes(colours);
            let mut normals = normals.levels(Content::Numbers);
            // Below a few pixels, neighbouring pictures would run together.
            colours.truncate(SHEET_LEVELS);
            normals.truncate(SHEET_LEVELS);
            pack.add(&squeeze(&self.cache, &colours, Format::Colour, &mut used)?)?;
            pack.add(&squeeze(&self.cache, &normals, Format::Numbers, &mut used)?)?;
        }
        for (_, portrait) in &portraits {
            pack.add(bytemuck::cast_slice(&portrait.pixels))?;
        }
        if let Some(cache) = &self.cache {
            forget(cache, &used);
        }
        pack.finish(ModelIndex {
            portraits: portraits.into_iter().map(|(asset, _)| asset).collect(),
            textures: Stack {
                side: TEXTURE,
                levels: TEXTURE.ilog2() + 1,
                layers: self.holes.len() as u32,
            },
            sheets: Stack {
                side: SHEET,
                levels: SHEET_LEVELS as u32,
                layers,
            },
            forms,
        })
    }
}

/// Down to pictures of six pixels.
const SHEET_LEVELS: usize = 6;

/// Compresses a picture with its smaller versions, or finds the result of an
/// earlier time.
pub(crate) fn squeeze(
    cache: &Option<PathBuf>,
    levels: &[Image],
    format: Format,
    used: &mut Vec<PathBuf>,
) -> Result<Vec<u8>, String> {
    let make = || levels.iter().flat_map(|it| compress(it, format)).collect();
    let Some(cache) = cache else {
        return Ok(make());
    };
    let mut hasher = DefaultHasher::new();
    hasher.write_u8(format as u8);
    for level in levels {
        hasher.write_u32(level.width);
        hasher.write(bytemuck::cast_slice(&level.pixels));
    }
    let path = cache.join(format!("{:016x}.blocks", hasher.finish()));
    used.push(path.clone());
    if let Ok(blocks) = fs::read(&path) {
        return Ok(blocks);
    }
    let blocks: Vec<u8> = make();
    // Without a cache it only takes longer the next time.
    let _ = fs::create_dir_all(cache).and_then(|()| fs::write(&path, &blocks));
    Ok(blocks)
}

/// Deletes compressed pictures that nothing uses any more.
pub(crate) fn forget(cache: &Path, used: &[PathBuf]) {
    for file in fs::read_dir(cache).into_iter().flatten().flatten() {
        let path = file.path();
        let old = path.extension().is_some_and(|it| it == "blocks") && !used.contains(&path);
        if old {
            let _ = fs::remove_file(path);
        }
    }
}

/// A scanned plant or rock, and which pieces of its file make up each form.
struct Scanned {
    asset: &'static str,
    source: &'static str,
    forms: &'static [&'static [&'static str]],
    scale: f32,
    /// Plants bend in the wind and let light through. Rocks do not.
    soft: bool,
    /// Shares of the triangles for the coarser versions.
    coarser: [f32; 2],
}

const SCANNED: [Scanned; 9] = [
    Scanned {
        asset: "fern",
        source: "fern_02",
        forms: &[
            &["fern_02_a"],
            &["fern_02_b"],
            &["fern_02_c"],
            &["fern_02_d"],
        ],
        scale: 1.35,
        soft: true,
        coarser: [0.5, 0.22],
    },
    Scanned {
        asset: "calathea",
        source: "calathea_orbifolia_01",
        forms: &[
            &["calathea_orbifolia_01_a"],
            &["calathea_orbifolia_01_b"],
            &["calathea_orbifolia_01_c"],
        ],
        scale: 1.6,
        soft: true,
        coarser: [0.3, 0.08],
    },
    Scanned {
        asset: "anthurium",
        source: "anthurium_botany_01",
        forms: &[
            &["anthurium_botany_01_a"],
            &["anthurium_botany_01_b"],
            &["anthurium_botany_01_c"],
        ],
        scale: 1.5,
        soft: true,
        coarser: [0.18, 0.04],
    },
    Scanned {
        asset: "weed",
        source: "weed_plant_02",
        forms: &[
            &["weed_plant_02_a_LOD0"],
            &["weed_plant_02_b_LOD0"],
            &["weed_plant_02_c_LOD0"],
        ],
        scale: 1.8,
        soft: true,
        coarser: [0.25, 0.08],
    },
    Scanned {
        asset: "sapling",
        source: "pachira_aquatica_01",
        forms: &[
            &["pachira_aquatica_01_bark_c", "pachira_aquatica_01_leaves_c"],
            &["pachira_aquatica_01_bark_d", "pachira_aquatica_01_leaves_d"],
        ],
        scale: 1.7,
        soft: true,
        coarser: [0.25, 0.07],
    },
    Scanned {
        asset: "mossy_boulder",
        source: "rock_moss_set_01",
        forms: &[
            &["rock_moss_set_01_rock01"],
            &["rock_moss_set_01_rock02"],
            &["rock_moss_set_01_rock03"],
            &["rock_moss_set_01_rock04"],
            &["rock_moss_set_01_rock05"],
            &["rock_moss_set_01_rock06"],
        ],
        scale: 1.0,
        soft: false,
        coarser: [0.2, 0.03],
    },
    Scanned {
        asset: "mossy_rock",
        source: "rock_moss_set_02",
        forms: &[
            &["rock_moss_set_02_rock07"],
            &["rock_moss_set_02_rock08"],
            &["rock_moss_set_02_rock10"],
            &["rock_moss_set_02_rock11"],
            &["rock_moss_set_02_rock12"],
        ],
        scale: 0.75,
        soft: false,
        coarser: [0.18, 0.03],
    },
    Scanned {
        asset: "boulder",
        source: "boulder_01",
        forms: &[&["boulder_01"]],
        scale: 1.2,
        soft: false,
        coarser: [0.06, 0.008],
    },
    Scanned {
        asset: "fallen_log",
        source: "dead_tree_trunk",
        forms: &[&["dead_tree_trunk"]],
        scale: 1.6,
        soft: false,
        coarser: [0.04, 0.006],
    },
];

/// Where a scanned asset comes from: the folder of its download, the pieces
/// of its file that make up each form, and how much they are scaled. Each
/// piece stands on its own origin. `None` for assets the studio builds itself.
pub fn scanned(asset: &str) -> Option<(&'static str, &'static [&'static [&'static str]], f32)> {
    let found = SCANNED.iter().find(|it| it.asset == asset)?;
    Some((found.source, found.forms, found.scale))
}

/// Makes every plant and prepares every scan.
pub fn prepare(
    downloads: &Path,
    to: &Path,
    cache: &Path,
    pictures: Option<&Path>,
    mut tell: impl FnMut(&str),
) -> Result<(), String> {
    let mut baker = Baker::new(Some(cache));
    // The first layers are those that plants.rs counts on.
    baker.texture(foliage::blade(TEXTURE / 4), false);
    baker.texture(bark(&downloads.join("palm_tree_bark"))?, false);
    let [mut colours, normals] = bark(&downloads.join("chinese_hackberry_bark"))?;
    // Trunks in the tropics are grey rather than red.
    for pixel in &mut colours.pixels {
        let [r, g, b] = [0, 1, 2].map(|it| linear(pixel[it]));
        let grey = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let mixed = [(r, 1.06), (g, 1.0), (b, 0.88)];
        for (slot, (own, hue)) in pixel.iter_mut().zip(mixed) {
            *slot = crate::srgb((own * 0.3 + grey * hue * 0.7) * 1.7);
        }
    }
    baker.texture([colours, normals], false);
    baker.texture(sprays::sprays(downloads, 1, TEXTURE, &sprays::BROAD)?, true);
    baker.texture(sprays::sprays(downloads, 9, TEXTURE, &sprays::FIG)?, true);
    baker.texture(foliage::heart(TEXTURE), false);
    for (seed, kind) in [(17, &sprays::FEATHER), (25, &sprays::GLOSSY), (33, &sprays::LONG), (41, &sprays::TOOTHED)] {
        baker.texture(sprays::sprays(downloads, seed, TEXTURE, kind)?, true);
    }
    baker.texture(sprays::blooms(downloads, TEXTURE)?, true);
    let photo = Image::read(&downloads.join(foliage::PIGMENT))?;
    baker.texture(foliage::banana(&photo, TEXTURE), false);
    baker.texture(foliage::leaflet(&photo, TEXTURE), false);
    baker.texture(foliage::sheaths(TEXTURE), false);

    type Make = fn(u32, Detail) -> Mesh;
    let grown: [(&str, &[u32], Make, bool); 15] = [
        ("canopy_tree", &[1, 2, 3], plants::canopy_tree, true),
        ("round_tree", &[4, 5, 6], plants::round_tree, true),
        ("slim_tree", &[7, 8], plants::slim_tree, true),
        ("banyan", &[1, 2], plants::banyan, true),
        ("flame_tree", &[1, 2, 3], plants::flame_tree, true),
        ("coconut_palm", &[1, 2, 3, 4], plants::coconut_palm, true),
        ("column_tree", &[1, 2, 3], plants::column_tree, true),
        ("frangipani", &[1, 2, 3, 4], plants::frangipani, true),
        ("banana", &[1, 2, 3], plants::banana, true),
        ("taro", &[1, 2, 3], plants::taro, false),
        (
            "grass",
            &[1, 2, 3, 4],
            |seed, it| plants::grass(seed, 0.38, it),
            false,
        ),
        (
            "tall_grass",
            &[5, 6, 7],
            |seed, it| plants::grass(seed, 0.95, it),
            false,
        ),
        ("rice", &[1, 2, 11, 12, 21, 22], plants::rice, false),
        ("turf", &[1, 2, 3], plants::turf, false),
        // Three green ones, two in flower, one with orange leaves, and two with
        // large ones. The town counts on this order.
        ("shrub", &[1, 2, 3, 11, 12, 21, 31, 32], plants::shrub, false),
    ];
    for (asset, seeds, make, far) in grown {
        for &seed in seeds {
            let details = Detail::ALL.map(|detail| tidy(&make(seed, detail)));
            baker.form(asset, details.into(), far);
        }
    }
    for scanned in &SCANNED {
        tell(scanned.source);
        scan(&mut baker, &downloads.join(scanned.source), scanned)?;
    }
    baker.write(to, pictures, tell)
}

fn bark(folder: &Path) -> Result<[Image; 2], String> {
    Ok([
        Image::read(&folder.join("Diffuse.jpg"))?,
        Image::read(&folder.join("nor_gl.jpg"))?,
    ])
}

fn scan(baker: &mut Baker, folder: &Path, scanned: &Scanned) -> Result<(), String> {
    let mut model = Model::read(&folder.join("model.gltf"))?;
    let alpha = folder.join("alpha.png");
    if alpha.is_file() {
        let alpha = Image::read(&alpha)?;
        let leafy = |material: &&mut Material| material.holes || material.name.contains("leaves");
        for material in model.materials.iter_mut().filter(leafy) {
            let Some(colours) = &mut material.colour else {
                continue;
            };
            for (pixel, alpha) in colours.pixels.iter_mut().zip(&alpha.pixels) {
                pixel[3] = alpha[0];
            }
            material.holes = true;
        }
    }
    let glow = if scanned.soft { 0.55 } else { 0.0 };
    let used: Vec<bool> = (0..model.materials.len())
        .map(|index| {
            let mut pieces = model.pieces.iter();
            pieces.any(|piece| piece.material == index)
        })
        .collect();
    let skins: Vec<Skin> = model
        .materials
        .iter()
        .zip(&used)
        .map(|(material, &used)| {
            if used {
                let wood = material.name.contains("bark");
                baker.material(material, if wood { 0.0 } else { glow })
            } else {
                Skin::default()
            }
        })
        .collect();
    for names in scanned.forms {
        let mut mesh = Mesh::default();
        for name in *names {
            let mut pieces = model.pieces.iter();
            let piece = pieces
                .find(|piece| piece.name == *name)
                .ok_or_else(|| format!("{}: there is no {name}", folder.display()))?;
            let holes = model.materials[piece.material].holes;
            add_piece(&mut mesh, piece, skins[piece.material], holes, piece.origin);
        }
        finish(&mut mesh, scanned.scale, scanned.soft);
        let versions = scanned.coarser.map(|share| coarser(&mesh, share, 0.12));
        let [medium, low] = versions;
        baker.form(scanned.asset, vec![tidy(&mesh), medium, low], false);
    }
    Ok(())
}

/// Adds triangles of a model, as if `origin` were the middle of the world.
pub fn add_piece(
    mesh: &mut Mesh,
    piece: &crate::model::Piece,
    skin: Skin,
    holes: bool,
    origin: Vec3,
) {
    let first = mesh.corners.len() as u32;
    for ((place, normal), uv) in piece.places.iter().zip(&piece.normals).zip(&piece.uvs) {
        mesh.add(Corner {
            position: *place - origin,
            normal: *normal,
            uv: *uv,
            // Textures are multiplied by twice the tint.
            colour: Vec3::splat(0.5),
            open: 1.0,
            sway: Vec3::ZERO,
            phase: 0.0,
            skin,
        });
    }
    let indices = piece.triangles.iter().map(|index| index + first);
    if holes {
        mesh.cutout.extend(indices);
    } else {
        mesh.solid.extend(indices);
    }
}

/// Scales a scan, and works out how the wind moves it and where it is dark.
pub fn finish(mesh: &mut Mesh, scale: f32, soft: bool) {
    for corner in &mut mesh.corners {
        corner.position *= scale;
    }
    let (low, high) = mesh.bounds();
    let tall = (high.y - low.y).max(1e-3);
    for corner in &mut mesh.corners {
        let t = ((corner.position.y - low.y) / tall).clamp(0.0, 1.0);
        if soft {
            let out = vec3(corner.position.x, 0.0, corner.position.z).length() / tall;
            corner.open = 0.4 + 0.6 * smoothstep(0.0, 0.6, t.max(out * 0.5));
            corner.sway = vec3(0.0, 0.5 * t * t, 0.5 * t);
            corner.phase = (corner.position.x * 1.7 + corner.position.z * 2.3).rem_euclid(1.0);
        }
    }
}
