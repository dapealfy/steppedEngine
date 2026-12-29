//! Plants, rocks and models. The GPU grows them from rules wherever something
//! looks, and decides itself what to draw: see grow.wgsl, arrange.wgsl and
//! plants.wgsl. The processor only says which squares of ground to go through.
//! Grass is drawn blade by blade: see blades.wgsl.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{
    AtomicBool,
    Ordering::{Acquire, Release},
};

use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use studio_assets::library::{self, Form, ModelIndex, Stack};
use studio_assets::mesh::Packed;
use studio_assets::{Format, Pack};
use studio_core::{
    Atlas, Gpu, Group, HeightField, Id, MaskBy, Object, Planting, Pool, Raster, Scene, Terrain,
    find_built_in,
};
use wgpu::util::DeviceExt;

use crate::World;
use crate::felled::{Felled, List};
use crate::frame::{CASCADES, Cascade, SHADOW_SIZE, Volume};
use crate::kinds::Tilled;
use crate::roads::Lists;
use crate::town::Towns;

/// The camera and the nearest four shadow maps. These numbers match growth.wgsl.
pub const VIEWS: usize = 5;
const MODELS: usize = 96;
const VERSIONS: usize = 4;
const LISTS: usize = VIEWS * MODELS * VERSIONS;
/// Cells along each side of a tile.
const CELLS: f32 = 16.0;
/// Stands for "no version" in a model's shadows.
const NONE: u32 = 9;
/// How wide the texels of a shadow map are decides which versions of the plants throw the shadows
/// in it, not which of the maps it is: up to 8 cm the finest, up to 30 cm coarser ones, and up to
/// 2.5 m the pictures of trees. Beyond that no plant is in it. Matches `without_trees` in
/// light.wgsl.
const CLASSES: [f32; 3] = [0.08, 0.3, 2.5];
/// The class of the maps that have no plants.
const BARE: usize = CLASSES.len();

fn class_of(cascade: &Cascade) -> usize {
    CLASSES.iter().take_while(|it| cascade.texel > **it).count()
}

/// How far a plant can stand outside its own square, in squares. Matches grow.wgsl.
const STRAY: f32 = 0.32;
/// How many plants, and how many uses of them in all views, a frame has room for.
const MOST_INSTANCES: u32 = 260_000;
const MOST_USES: u32 = 420_000;
const MOST_TILES: usize = 16_384;
/// Texels along each side of the map that says where trees cover the ground.
const COVER: u32 = 1024;
/// Places along each side of the world that the census looks at. Matches grow.wgsl.
const CENSUS: u32 = 512;

/// Versions with holes come this many draws after the solid ones, and pictures
/// from all sides as many after those.
const DRAWS: usize = 7 * MODELS;

/// The most blades that a tuft of grass has.
const MOST_BLADES: u32 = 128;
/// A tuft has all of its blades while it is half as high again as the first of these, in
/// pixels, and from there on fewer and wider ones. Below each of them a coarser version takes
/// over, which has so many of the blades. Matches blades.wgsl.
const TUFT_NEEDS: [f32; 2] = [32.0, 14.0];
const FEWER_BLADES: [f32; 2] = [0.5, 0.2];

/// How blades.wgsl makes a tuft of some grass: how many blades it has from close by, how long
/// the longest are and how far from its middle they stand, in metres, and how far they lie
/// down, from 0 to 1. Nothing for what is not grass.
fn tuft(asset: &str) -> Option<[f32; 4]> {
    match asset {
        "turf" => Some([128.0, 0.085, 0.36, 0.75]),
        "grass" => Some([72.0, 0.20, 0.25, 0.55]),
        "tall_grass" => Some([44.0, 0.90, 0.17, 0.40]),
        _ => None,
    }
}

/// Plantings that the shader treats in their own way. Matches growth.wgsl.
mod habit {
    /// It grows in paddies, which the ground shows wherever its rules accept it.
    pub const RICE: u32 = 1;
    /// Palms and bananas, which may stand on the tracks between paddies.
    pub const SLENDER: u32 = 2;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Rule {
    by: u32,
    invert: u32,
    low: f32,
    high: f32,
    fade: f32,
    size: f32,
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct PlantingData {
    cell: f32,
    seed: u32,
    choices: u32,
    count: u32,
    smallest: f32,
    largest: f32,
    lean: f32,
    sink: f32,
    rules: u32,
    painted: u32,
    reach: f32,
    lowest: f32,
    crowns: f32,
    /// One of [`habit`].
    habit: u32,
    _pad: [f32; 2],
    mask: [Rule; Planting::MAX_RULES],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Model {
    centre: Vec3,
    radius: f32,
    height: f32,
    sheet: f32,
    sheet_radius: f32,
    versions: u32,
    sheet_centre: Vec3,
    reach: f32,
    needs: [f32; 4],
    /// The version for each class of shadow maps: see [`CLASSES`].
    shadows: [u32; 4],
    /// See [`tuft`], or nothing but zeros.
    blades: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Version {
    corner: i32,
    solid: [u32; 2],
    cutout: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Choice {
    until: f32,
    model: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Tile {
    x: i32,
    z: i32,
    planting: u32,
    views: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Instance {
    pub position: Vec3,
    pub scale: f32,
    pub turn: [f32; 4],
    pub model: u32,
    tone: f32,
    phase: f32,
    /// How far away it ends, as a share of the usual distance, or 0 for never.
    limit: f32,
}

/// Trees and rocks that are being grown around a place, for physics: see
/// [`Plants::gather`].
pub struct Gathering {
    copy: wgpu::Buffer,
    size: u64,
    ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

#[derive(Default)]
pub struct BakedPlants {
    pub instances: Vec<Instance>,
    pub thinned: Vec<Id>,
    pub missing: Vec<String>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Growth {
    sides: [[Vec4; 6]; VIEWS],
    pixels: f32,
    models: u32,
    objects: u32,
    map_tiles: u32,
    map_step: u32,
    most_instances: u32,
    most_uses: u32,
    square: u32,
    plantings: u32,
    /// The first form of the turf that lawns are made of, and how many there are.
    turf: u32,
    turves: u32,
    /// Like `pixels`, at the size that the picture usually has.
    usual: f32,
    /// The class of each shadow map: see [`CLASSES`].
    classes: [u32; VIEWS - 1],
}

/// A small picture of an asset for the interface.
pub struct Portrait {
    pub asset: String,
    /// Pixels along each side, and four bytes for each of them.
    pub side: u32,
    pub pixels: Vec<u8>,
}

/// Models on the GPU: those of the library, and those of the project.
struct Models {
    forms: Vec<Form>,
    portraits: Vec<Portrait>,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    table: wgpu::Buffer,
    versions: wgpu::Buffer,
    /// Colours and normals, up close and as pictures from all sides.
    textures: [wgpu::TextureView; 4],
    /// The first index of the square that shows a picture.
    square: u32,
    /// Where the draws of all that throws shadows into a map of the first class and into one of the
    /// second are in the list of a view: of what is solid, and of what has holes.
    close: [[Vec<u64>; 2]; 2],
    /// The models that are tufts of grass, as runs of their numbers.
    tufts: Vec<Range<u32>>,
}

/// What the buffers were last filled from.
#[derive(Default)]
struct Known {
    plantings: Vec<Planting>,
    sea: Option<f32>,
    spacing: f32,
    objects: Vec<Object>,
    ground: u64,
    pools: Option<Vec<Pool>>,
    heights: Option<wgpu::Texture>,
    roads: Option<wgpu::Buffer>,
    /// Where lots are, and so also which gardens there are.
    lots: Option<wgpu::Texture>,
}

pub struct Plants {
    /// Layout of what drawing needs, bind group 3.
    pub layout: wgpu::BindGroupLayout,
    models: Models,
    sampler: wgpu::Sampler,
    group: wgpu::BindGroup,
    grow: Passes,
    buffers: Buffers,
    atlas: Atlas,
    lakes: wgpu::Texture,
    /// How much of the ground lies below trees, and whether that is up to date.
    cover: wgpu::Texture,
    cover_group: wgpu::BindGroup,
    /// Where rice grows, or a single texel if nobody plants any.
    fields: wgpu::Texture,
    fields_group: Option<wgpu::BindGroup>,
    /// Like `maps`, but without the fields, which are drawn with it.
    maps_for_fields: Option<wgpu::BindGroup>,
    no_fields: wgpu::Texture,
    /// The same on its way to this side, and once it is here.
    arriving: Option<(wgpu::Buffer, Arc<AtomicBool>)>,
    tilled: Option<Tilled>,
    covered: bool,
    /// Goes up whenever the cover is drawn again.
    cover_revision: u64,
    surface_sampler: wgpu::Sampler,
    maps: Option<wgpu::BindGroup>,
    rules: Option<wgpu::BindGroup>,
    known: Known,
    /// For each planting that is shown: what the shader needs, and how to find
    /// the squares where it may grow.
    shown: Vec<Shown>,
    objects: u32,
    /// The trees that do not stand, and whether the shader has yet to be told.
    felled: (Vec<Felled>, bool),
    /// The classes of the shadow maps of this frame.
    classes: [usize; VIEWS - 1],
    solid: wgpu::RenderPipeline,
    /// Draws tufts of grass blade by blade.
    blades: wgpu::RenderPipeline,
    blade_shadow: wgpu::RenderPipeline,
    cutout: [wgpu::RenderPipeline; 2],
    sheet: [wgpu::RenderPipeline; 2],
    solid_shadow: wgpu::RenderPipeline,
    cutout_shadow: wgpu::RenderPipeline,
    sheet_shadow: wgpu::RenderPipeline,
}

struct Shown {
    id: Id,
    data: PlantingData,
    /// The heights that its rules leave over.
    heights: (f32, f32),
    tallest: f32,
    /// Whether any of it is in the shadow maps of each class.
    throws: [bool; BARE + 1],
}

struct Passes {
    frame: wgpu::BindGroup,
    maps_layout: wgpu::BindGroupLayout,
    rules_layout: wgpu::BindGroupLayout,
    grow: wgpu::ComputePipeline,
    place: wgpu::ComputePipeline,
    cover: wgpu::ComputePipeline,
    fields: wgpu::ComputePipeline,
    tilled: wgpu::ComputePipeline,
    census: wgpu::ComputePipeline,
    arrange: wgpu::ComputePipeline,
    sort: wgpu::ComputePipeline,
    arrange_group: Option<wgpu::BindGroup>,
    sort_group: Option<wgpu::BindGroup>,
}

struct Buffers {
    growth: wgpu::Buffer,
    plantings: wgpu::Buffer,
    tiles: wgpu::Buffer,
    choices: wgpu::Buffer,
    places: wgpu::Buffer,
    objects: wgpu::Buffer,
    instances: wgpu::Buffer,
    uses: wgpu::Buffer,
    counters: wgpu::Buffer,
    order: wgpu::Buffer,
    sorted: wgpu::Buffer,
    draws: wgpu::Buffer,
    groups: wgpu::Buffer,
    felled: wgpu::Buffer,
}

/// What the scene pass and the shadow passes are drawn with.
pub struct Targets<'a> {
    /// Layouts with four groups each: the frame, the terrain, the light (or
    /// nothing), and the plants.
    pub scene: &'a wgpu::PipelineLayout,
    pub shadow: &'a wgpu::PipelineLayout,
    /// For what is drawn after the water, with one sample for each pixel.
    pub late: &'a wgpu::PipelineLayout,
    pub light: wgpu::TextureFormat,
    pub depth: wgpu::TextureFormat,
    pub samples: u32,
}

/// Layout of bind group 3.
pub fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let buffer = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let seen = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let stack = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let storage = wgpu::BufferBindingType::Storage { read_only: true };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("plants"),
        entries: &[
            buffer(0, storage),
            buffer(1, storage),
            buffer(2, wgpu::BufferBindingType::Uniform),
            seen(3, stack),
            seen(4, stack),
            seen(5, stack),
            seen(6, stack),
            wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..seen(
                    7,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                )
            },
            seen(
                8,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            // The height of the ground depends on it, too.
            wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..seen(
                    9,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                )
            },
        ],
    })
}

/// A map of the whole world for a shader to write, with this many texels a side.
fn world_map(device: &wgpu::Device, label: &str, side: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

impl Plants {
    pub fn new(
        gpu: &Gpu,
        frame: &wgpu::Buffer,
        layout: wgpu::BindGroupLayout,
        targets: &Targets<'_>,
    ) -> Self {
        let device = &gpu.device;
        let models = Models::none(gpu);
        let buffers = Buffers::new(device);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("plants"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let cover = world_map(device, "cover", COVER);
        let no_fields = world_map(device, "no fields", 1);
        let group = draw_group(device, &layout, (&buffers, &cover, &no_fields), &models, &sampler);
        let source = wgsl!(
                "shaders/frame.wgsl",
                "shaders/marks.wgsl",
                "shaders/wind.wgsl",
                "shaders/atmosphere.wgsl",
                "shaders/clouds.wgsl",
                "shaders/light.wgsl",
                "shaders/plants.wgsl",
            );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("plants"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline =
            |vertex, fragment, kind| pipeline(device, &module, targets, vertex, fragment, kind);
        use Kind::{Covering, Shadow, Shown as Front, Solid};
        let blades = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("blades"),
            source: wgpu::ShaderSource::Wgsl(
                wgsl!(
                    "shaders/frame.wgsl",
                    "shaders/marks.wgsl",
                    "shaders/wind.wgsl",
                    "shaders/atmosphere.wgsl",
                    "shaders/clouds.wgsl",
                    "shaders/light.wgsl",
                    "shaders/noise.wgsl",
                    "shaders/sward.wgsl",
                    "shaders/plants.wgsl",
                    "shaders/blades.wgsl",
                )
                .into(),
            ),
        });
        let grow = Passes::new(device, frame);
        let cover_group = group_of(
            device,
            &grow.cover.get_bind_group_layout(3),
            &[wgpu::BindingResource::TextureView(
                &cover.create_view(&Default::default()),
            )],
        );
        Self {
            solid: pipeline("plant", Some("shade_solid"), Solid),
            blades: self::pipeline(device, &blades, targets, "blade", Some("shade_blade"), Solid),
            cutout: [
                pipeline("plant", Some("cover_cutout"), Covering),
                pipeline("plant", Some("shade_cutout"), Front),
            ],
            sheet: [
                pipeline("sheet", Some("cover_sheet"), Covering),
                pipeline("sheet", Some("shade_sheet"), Front),
            ],
            blade_shadow: self::pipeline(device, &blades, targets, "blade_shadow", None, Shadow),
            solid_shadow: pipeline("plant_shadow", None, Shadow),
            cutout_shadow: pipeline("cutout_shadow", Some("keep_solid"), Shadow),
            sheet_shadow: pipeline("sheet_shadow", Some("keep_solid_sheet"), Shadow),
            layout,
            models,
            sampler,
            group,
            grow,
            cover,
            cover_group,
            fields: no_fields.clone(),
            fields_group: None,
            maps_for_fields: None,
            no_fields,
            arriving: None,
            tilled: None,
            covered: false,
            cover_revision: 0,
            buffers,
            atlas: Atlas::new(gpu),
            lakes: lake_map(gpu, &[], 1.0),
            surface_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("slopes"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            maps: None,
            rules: None,
            known: Known::default(),
            shown: Vec::new(),
            objects: 0,
            felled: (Vec::new(), false),
            classes: [BARE; VIEWS - 1],
        }
    }

    /// The trees that lie on the ground or tip over, from the next frame on.
    pub fn set_felled(&mut self, trees: &[Felled]) {
        if self.felled.0 != trees {
            self.felled = (trees.to_vec(), true);
        }
    }

    /// The forms of every asset, for whoever wants to know their size.
    pub fn forms(&self) -> &[Form] {
        &self.models.forms
    }

    /// A picture of every asset.
    pub fn portraits(&self) -> &[Portrait] {
        &self.models.portraits
    }

    /// Takes the models of the library, and those of a project from their own
    /// files. The latter come with what the project calls them.
    pub fn load(
        &mut self,
        gpu: &Gpu,
        library: &Path,
        project: &[(String, PathBuf)],
    ) -> Result<(), String> {
        let mut packs: Vec<Pack<ModelIndex>> = vec![Pack::open(&library.join(library::FILE))?];
        for (key, path) in project {
            let mut pack: Pack<ModelIndex> = Pack::open(path)?;
            for form in &mut pack.about.forms {
                form.asset.clone_from(key);
            }
            for portrait in &mut pack.about.portraits {
                portrait.clone_from(key);
            }
            packs.push(pack);
        }
        self.models = Models::load(gpu, packs)?;
        let device = &gpu.device;
        self.group = draw_group(
            device,
            &self.layout,
            (&self.buffers, &self.cover, &self.fields),
            &self.models,
            &self.sampler,
        );
        // Everything else depends on the models.
        self.known = Known::default();
        (self.rules, self.grow.arrange_group) = (None, None);
        Ok(())
    }

    /// Finds out what there is to draw for the camera and the shadow maps.
    /// `pixels` is how many of them a metre covers one metre ahead, now and usually.
    pub fn grow(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        (world, roads, towns): (&World<'_>, &Lists, &Towns),
        eye: Vec3,
        (camera, cascades, casts): (&Volume, &[Cascade; CASCADES], [bool; CASCADES]),
        pixels: [f32; 2],
    ) {
        self.follow(gpu, world, towns);
        self.receive_fields(gpu);
        let mut sides = [[Vec4::W; 6]; VIEWS];
        sides[0][..5].copy_from_slice(&camera.sides());
        self.classes = std::array::from_fn(|map| class_of(&cascades[map]));
        for (((sides, cascade), casts), class) in sides[1..].iter_mut().zip(cascades).zip(casts).zip(self.classes) {
            if !casts || class == BARE {
                // Nothing is inside a map that is not drawn.
                *sides = [Vec4::W * -1e9; 6];
                continue;
            }
            sides[..5].copy_from_slice(&Volume::new(cascade.matrix).sides());
            sides[5] = sunward(cascade);
        }
        let mut tiles = self.tiles(world.heights, eye, &sides);
        tiles.truncate(MOST_TILES);
        let growth = self.growth(world, sides, pixels);
        let queue = &gpu.queue;
        queue.write_buffer(&self.buffers.growth, 0, bytemuck::bytes_of(&growth));
        queue.write_buffer(&self.buffers.tiles, 0, bytemuck::cast_slice(&tiles));
        if std::mem::take(&mut self.felled.1) {
            queue.write_buffer(&self.buffers.felled, 0, bytemuck::bytes_of(&List::of(&self.felled.0)));
        }

        self.prepare_groups(gpu, world.terrain, roads, towns);
        encoder.clear_buffer(&self.buffers.counters, 0, None);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("grow plants"),
            timestamp_writes: None,
        });
        let passes = &self.grow;
        pass.set_bind_group(0, &passes.frame, &[]);
        pass.set_bind_group(1, &self.maps, &[]);
        pass.set_bind_group(2, &self.rules, &[]);
        let fresh = !std::mem::replace(&mut self.covered, true);
        let tilled = (fresh && self.fields_group.is_some()).then(|| world_map(&gpu.device, "tilled", COVER));
        if fresh {
            self.cover_revision += 1;
            if let (Some(maps), Some(group)) = (&self.maps_for_fields, &self.fields_group) {
                pass.set_pipeline(&passes.fields);
                pass.set_bind_group(1, maps, &[]);
                pass.set_bind_group(3, group, &[]);
                pass.dispatch_workgroups(COVER.div_ceil(8), COVER.div_ceil(8), 1);
                pass.set_bind_group(1, &self.maps, &[]);
            }
            pass.set_pipeline(&passes.cover);
            pass.set_bind_group(3, &self.cover_group, &[]);
            pass.dispatch_workgroups(COVER.div_ceil(8), COVER.div_ceil(8), 1);
            if let Some(tilled) = &tilled {
                let view = tilled.create_view(&Default::default());
                let layout = passes.tilled.get_bind_group_layout(3);
                let group = group_of(&gpu.device, &layout, &[wgpu::BindingResource::TextureView(&view)]);
                pass.set_pipeline(&passes.tilled);
                pass.set_bind_group(3, &group, &[]);
                pass.dispatch_workgroups(COVER.div_ceil(8), COVER.div_ceil(8), 1);
            }
        }
        if !tiles.is_empty() {
            pass.set_pipeline(&passes.grow);
            pass.dispatch_workgroups(tiles.len() as u32, 1, 1);
        }
        if self.objects > 0 {
            pass.set_pipeline(&passes.place);
            pass.dispatch_workgroups(self.objects.div_ceil(64), 1, 1);
        }
        drop(pass);
        if fresh {
            self.send_fields(gpu, encoder, tilled);
        }
        let passes = &self.grow;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("arrange plants"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&passes.arrange);
        pass.set_bind_group(0, &passes.arrange_group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        drop(pass);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("sort plants"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&passes.sort);
        pass.set_bind_group(0, &passes.sort_group, &[]);
        pass.dispatch_workgroups_indirect(&self.buffers.groups, 0);
    }

    /// About how many of each planting there are in the whole world, at
    /// several hundred thousand places looked up. Expects the frame to know
    /// the world.
    pub fn census(
        &mut self,
        gpu: &Gpu,
        world: &World<'_>,
        roads: &Lists,
        towns: &Towns,
    ) -> Vec<(Id, u64)> {
        self.follow(gpu, world, towns);
        self.prepare_groups(gpu, world.terrain, roads, towns);
        let growth = self.growth(world, [[Vec4::W; 6]; VIEWS], [1.0; 2]);
        gpu.queue
            .write_buffer(&self.buffers.growth, 0, bytemuck::bytes_of(&growth));
        let size = (self.shown.len().max(1) * 4) as u64;
        let copy = buffer(
            &gpu.device,
            "census",
            size,
            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        );
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.clear_buffer(&self.buffers.counters, 0, None);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.grow.census);
        pass.set_bind_group(0, &self.grow.frame, &[]);
        pass.set_bind_group(1, &self.maps, &[]);
        pass.set_bind_group(2, &self.rules, &[]);
        pass.dispatch_workgroups(CENSUS / 8, CENSUS / 8, 1);
        drop(pass);
        encoder.copy_buffer_to_buffer(&self.buffers.counters, 16, &copy, 0, size);
        encoder.map_buffer_on_submit(&copy, wgpu::MapMode::Read, .., |result| {
            result.expect("a new buffer can be mapped");
        });
        gpu.queue.submit([encoder.finish()]);
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes");
        let bytes = copy.get_mapped_range(..).expect("it was mapped above");
        let sums: Vec<u32> = bytemuck::pod_collect_to_vec(&bytes);
        let squares = world.scene.size.powi(2);
        let count = |(shown, sum): (&Shown, u32)| {
            let share = f64::from(sum) / 1000.0 / f64::from(CENSUS).powi(2);
            let cells = f64::from(squares) / f64::from(shown.data.cell).powi(2);
            (shown.id, (share * cells).round() as u64)
        };
        self.shown.iter().zip(sums).map(count).collect()
    }

    /// The bind group for drawing. Every pipeline in a pass expects it.
    pub fn group(&self) -> &wgpu::BindGroup {
        &self.group
    }

    /// How much of the ground lies below trees, and a number that goes up
    /// whenever that is drawn again.
    pub fn cover(&self) -> (&wgpu::Texture, u64) {
        (&self.cover, self.cover_revision)
    }

    /// What the ground takes on from the plants: how it reads both maps, how much of it lies
    /// below trees, and where the rules of the rice accept it.
    pub fn on_ground(&self) -> (&wgpu::Sampler, [&wgpu::Texture; 2]) {
        (&self.sampler, [&self.cover, &self.fields])
    }

    /// Which squares of the world rice grows in, once it is known.
    pub fn tilled(&self) -> Option<&Tilled> {
        self.tilled.as_ref()
    }

    /// Copies the map of the fields for this side to read, which takes a few frames.
    fn send_fields(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, map: Option<wgpu::Texture>) {
        (self.arriving, self.tilled) = (None, None);
        let Some(map) = map else {
            self.tilled = Some(Arc::new((1, vec![false])));
            return;
        };
        let row = map.width() * 4;
        let copy = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fields"),
            size: u64::from(row * map.height()),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            map.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &copy,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            map.size(),
        );
        let ready = Arc::new(AtomicBool::new(false));
        let done = ready.clone();
        encoder.map_buffer_on_submit(&copy, wgpu::MapMode::Read, .., move |it| done.store(it.is_ok(), Release));
        self.arriving = Some((copy, ready));
    }

    fn receive_fields(&mut self, gpu: &Gpu) {
        if self.arriving.is_none() {
            return;
        }
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        let Some((copy, _)) = self.arriving.take_if(|it| it.1.load(Acquire)) else {
            return;
        };
        if let Ok(bytes) = copy.get_mapped_range(..) {
            let tilled = bytes.chunks_exact(4).map(|texel| texel[0] > 127).collect();
            self.tilled = Some(Arc::new((COVER as usize, tilled)));
        }
    }

    /// Draws what the camera sees. Expects all four groups to be bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let ([cover, shade], [cover_sheet, shade_sheet]) = (&self.cutout, &self.sheet);
        self.draw_view(pass, 0, [Some(&self.solid), Some(cover), Some(cover_sheet)]);
        self.draw_view(pass, 0, [None, Some(shade), Some(shade_sheet)]);
    }

    /// Draws into the shadow map of a cascade.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, cascade: usize) {
        let pipelines = [&self.solid_shadow, &self.cutout_shadow, &self.sheet_shadow].map(Some);
        if self.classes.get(cascade).is_some_and(|it| *it < BARE) {
            self.draw_view(pass, cascade + 1, pipelines);
        }
    }

    /// Draws into the shadow map of a lamp, with its view bound in place of the sun's, all
    /// that throws shadows into two maps of the sun: the widest of those that show the leaves
    /// of a tree, and the next one, which reaches as far as the lamps that throw shadows. Both are
    /// drawn in every frame.
    pub fn draw_lamp_shadow(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.models.forms.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, self.models.corners.slice(..));
        pass.set_index_buffer(self.models.indices.slice(..), wgpu::IndexFormat::Uint32);
        let views = [0, 1].map(|class| self.classes.iter().rposition(|it| *it == class).map(|map| map + 1));
        for (part, pipeline) in [&self.solid_shadow, &self.cutout_shadow].into_iter().enumerate() {
            pass.set_pipeline(pipeline);
            for (view, draws) in views.iter().zip(&self.models.close) {
                let Some(view) = view else { continue };
                for at in &draws[part] {
                    pass.draw_indexed_indirect(&self.buffers.draws, (view * DRAWS * 20) as u64 + at);
                }
            }
        }
    }

    fn draw_view(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: usize,
        pipelines: [Option<&wgpu::RenderPipeline>; 3],
    ) {
        let models = self.models.forms.len() as u32;
        if models == 0 {
            return;
        }
        pass.set_vertex_buffer(0, self.models.corners.slice(..));
        pass.set_index_buffer(self.models.indices.slice(..), wgpu::IndexFormat::Uint32);
        let parts = [
            (0, models * 3),
            (3 * MODELS, models * 3),
            (6 * MODELS, models),
        ];
        for (pipeline, (first, count)) in pipelines.into_iter().zip(parts) {
            let Some(pipeline) = pipeline else { continue };
            let offset = (view * DRAWS + first) * 20;
            pass.set_pipeline(pipeline);
            if first > 0 {
                pass.multi_draw_indexed_indirect(&self.buffers.draws, offset as u64, count);
                continue;
            }
            // Tufts generate their own vertices for the camera and for the finest maps of the sun.
            let draw = |pass: &mut wgpu::RenderPass<'_>, models: Range<u32>| {
                let offset = offset + models.start as usize * 3 * 20;
                pass.multi_draw_indexed_indirect(&self.buffers.draws, offset as u64, models.len() as u32 * 3);
            };
            let mut from = 0;
            for tufts in &self.models.tufts {
                draw(pass, from..tufts.start);
                from = tufts.end;
            }
            draw(pass, from..models);
            if view == 0 || self.classes[view - 1] == 0 {
                pass.set_pipeline(if view == 0 { &self.blades } else { &self.blade_shadow });
                self.models.tufts.iter().for_each(|tufts| draw(pass, tufts.clone()));
            }
        }
    }

    /// The numbers that growing needs besides the rules.
    fn growth(&self, world: &World<'_>, sides: [[Vec4; 6]; VIEWS], [pixels, usual]: [f32; 2]) -> Growth {
        let maps = self.shown.iter().find(|it| it.data.painted != u32::MAX);
        let side = world.scene.resolution();
        Growth {
            sides,
            pixels,
            models: self.models.forms.len() as u32,
            objects: self.objects,
            map_tiles: if maps.is_some() {
                side.div_ceil(Raster::TILE as u32)
            } else {
                1
            },
            // A draft of the terrain has fewer samples than the map.
            map_step: (world.terrain.spacing() * (side - 1) as f32 / world.scene.size)
                .round()
                .max(1.0) as u32,
            most_instances: MOST_INSTANCES,
            most_uses: MOST_USES,
            square: self.models.square,
            plantings: self.shown.len() as u32,
            turf: self.models.forms.iter().position(|it| it.asset == "turf").unwrap_or(0) as u32,
            turves: self.models.forms.iter().filter(|it| it.asset == "turf").count() as u32,
            usual,
            classes: self.classes.map(|it| it as u32),
        }
    }

    /// Brings the buffers up to date with the scene.
    fn follow(&mut self, gpu: &Gpu, world: &World<'_>, towns: &Towns) {
        let scene = world.scene;
        let spacing = world.terrain.spacing();
        let current = (&self.known.plantings, self.known.sea, self.known.spacing);
        if current != (&scene.plantings, scene.sea, spacing) {
            self.known.plantings.clone_from(&scene.plantings);
            (self.known.sea, self.known.spacing) = (scene.sea, spacing);
            self.follow_plantings(gpu, scene);
        }
        let other_lots = self.known.lots.as_ref() != Some(&towns.map);
        if other_lots {
            self.known.lots = Some(towns.map.clone());
            self.maps = None;
            self.covered = false;
        }
        let current = (&self.known.objects, self.known.ground);
        if other_lots || current != (&scene.objects, world.revision) {
            self.known.objects.clone_from(&scene.objects);
            if self.known.ground != world.revision {
                self.known.ground = world.revision;
                self.covered = false;
            }
            self.follow_objects(gpu, scene, world.heights, towns);
        }
        if self.known.pools.as_deref() != Some(world.pools) {
            self.known.pools = Some(world.pools.to_vec());
            self.lakes = lake_map(gpu, world.pools, scene.size);
            self.maps = None;
        }
    }

    fn follow_plantings(&mut self, gpu: &Gpu, scene: &Scene) {
        self.covered = false;
        let visible = || scene.plantings.iter().filter(|it| it.visible);
        let maps: Vec<&Raster> = visible()
            .filter_map(|it| it.map().map(AsRef::as_ref))
            .collect();
        self.atlas.hold(gpu, &maps);
        let (mut choices, mut places): (Vec<Choice>, Vec<u32>) = (Vec::new(), Vec::new());
        self.shown.clear();
        for planting in visible() {
            let first = choices.len();
            let whole: f32 = planting.mix.iter().map(|it| it.share).sum();
            let mut until = 0.0;
            let (mut tallest, mut furthest, mut crown) = (0.0_f32, 0.0_f32, 0.0);
            let mut throws = [false; BARE + 1];
            for part in &planting.mix {
                let forms = || {
                    let forms = self.models.forms.iter().enumerate();
                    forms.filter(|(_, form)| form.asset == part.asset)
                };
                let count = forms().count().max(1) as f32;
                for (index, form) in forms() {
                    until += part.share / whole / count;
                    tallest = tallest.max(form.high[1] - form.low[1]);
                    furthest = furthest.max(reach(form));
                    for (throws, version) in throws.iter_mut().zip(shadows(form)) {
                        *throws |= version != NONE;
                    }
                    if form.sheet.is_some() {
                        // Crowns are not quite as wide as the box around them.
                        let wide = 0.4 * (form.high[0] - form.low[0] + form.high[2] - form.low[2]);
                        let area = std::f32::consts::PI * (0.5 * wide).powi(2);
                        crown += area * part.share / whole / count;
                    }
                    choices.push(Choice {
                        until,
                        model: index as u32,
                    });
                }
            }
            if choices.len() == first {
                // The library is missing, or an imported model.
                continue;
            }
            let painted = planting.map().map(|map| {
                let first = places.len() as u32;
                places.extend(self.atlas.places(map));
                first
            });
            let tallest = tallest * planting.largest;
            let data = self.planting_data(planting, scene);
            let size = 0.5 * (planting.smallest + planting.largest);
            let data = PlantingData {
                reach: furthest * planting.largest,
                crowns: crown * size * size * planting.density / 10_000.0,
                choices: first as u32,
                count: (choices.len() - first) as u32,
                painted: painted.unwrap_or(u32::MAX),
                ..data
            };
            let mut heights = (data.lowest, f32::MAX);
            for rule in &planting.mask {
                if rule.by == MaskBy::Height && !rule.invert {
                    heights.0 = heights.0.max(rule.from - rule.fade);
                    heights.1 = heights.1.min(rule.to + rule.fade);
                }
            }
            self.shown.push(Shown {
                id: planting.id,
                data,
                heights,
                tallest,
                throws,
            });
        }
        let data: Vec<PlantingData> = self.shown.iter().map(|it| it.data).collect();
        let device = &gpu.device;
        let farmed = data.iter().any(|it| it.habit == habit::RICE);
        if farmed != self.fields_group.is_some() {
            self.fields = if farmed { world_map(device, "fields", COVER) } else { self.no_fields.clone() };
            self.fields_group = farmed.then(|| {
                let view = self.fields.create_view(&Default::default());
                let layout = self.grow.fields.get_bind_group_layout(3);
                group_of(device, &layout, &[wgpu::BindingResource::TextureView(&view)])
            });
            self.group = draw_group(
                device,
                &self.layout,
                (&self.buffers, &self.cover, &self.fields),
                &self.models,
                &self.sampler,
            );
        }
        let storage = |label, bytes: &[u8]| {
            // Empty buffers can't be bound.
            let bytes = if bytes.is_empty() { &[0; 256] } else { bytes };
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytes,
                usage: wgpu::BufferUsages::STORAGE,
            })
        };
        self.buffers.plantings = storage("plantings", bytemuck::cast_slice(&data));
        self.buffers.choices = storage("choices", bytemuck::cast_slice(&choices));
        self.buffers.places = storage("painted places", bytemuck::cast_slice(&places));
        // The atlas may have moved to a larger texture.
        (self.rules, self.maps) = (None, None);
    }

    fn planting_data(&self, planting: &Planting, scene: &Scene) -> PlantingData {
        let mut mask = [Rule::default(); Planting::MAX_RULES];
        for (slot, rule) in mask.iter_mut().zip(&planting.mask) {
            *slot = Rule {
                by: rule.by as u32,
                invert: rule.invert.into(),
                low: rule.from,
                high: rule.to,
                fade: rule.fade,
                size: rule.size,
                _pad: [0.0; 2],
            };
        }
        let group = |asset: &str| find_built_in(asset).map(|it| it.group);
        let grows = planting.mix.iter().any(|it| {
            let group = group(&it.asset);
            matches!(group, Some(Group::Trees | Group::Plants | Group::Grass))
        });
        let only = |assets: &[&str]| planting.mix.iter().all(|it| assets.contains(&it.asset.as_str()));
        let habit = if only(&["rice"]) {
            habit::RICE
        } else if only(&["coconut_palm", "banana"]) {
            habit::SLENDER
        } else {
            0
        };
        PlantingData {
            habit,
            cell: 100.0 / planting.density.sqrt(),
            seed: planting.seed,
            smallest: planting.smallest,
            largest: planting.largest.max(planting.smallest),
            lean: planting.lean,
            sink: planting.sink,
            rules: planting.mask.len() as u32,
            // No plant of the land grows in the sea.
            lowest: match scene.sea {
                Some(sea) if grows => sea + 0.3,
                _ => -1.0e6,
            },
            mask,
            ..Default::default()
        }
    }

    fn follow_objects(&mut self, gpu: &Gpu, scene: &Scene, heights: &HeightField, towns: &Towns) {
        let instances = self.placements(scene, heights, towns);
        self.objects = instances.len() as u32;
        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        if bytes.len() as u64 > self.buffers.objects.size() {
            let size = bytes.len().next_power_of_two() as u64;
            let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
            self.buffers.objects = buffer(&gpu.device, "objects", size, usage);
            self.rules = None;
        }
        gpu.queue.write_buffer(&self.buffers.objects, 0, bytes);
    }

    /// Bake the last complete frame's rules, using the same maps and frame
    /// uniforms. No camera frustum, distance fade or per-frame instance limit.
    pub fn bake(
        &self,
        gpu: &Gpu,
        scene: &Scene,
        heights: &HeightField,
        towns: &Towns,
    ) -> Result<BakedPlants, String> {
        let mut instances = self.placements(scene, heights, towns);
        // Scanned hand-placed objects have their own glTF prefabs and colliders.
        instances.retain(|it| {
            it.limit > 0.0
                || library::scanned(&self.models.forms[it.model as usize].asset).is_none()
        });
        let mut thinned = Vec::new();
        for (planting, shown) in self.shown.iter().enumerate() {
            // Bound the number of candidates on multi-kilometre grass fields.
            let cells = scene.size / shown.data.cell;
            let stride = (cells / 1536.0).ceil().max(1.0) as i32;
            if stride > 1 {
                thinned.push(shown.id);
            }
            let radius = ((cells * 0.5 + STRAY) / (CELLS * stride as f32)).ceil() as i32;
            let tiles: Vec<_> = (-radius..radius)
                .flat_map(|z| {
                    (-radius..radius).map(move |x| Tile {
                        x,
                        z,
                        planting: planting as u32,
                        views: (stride as u32) << VIEWS,
                    })
                })
                .collect();
            for batch in tiles.chunks(MOST_INSTANCES as usize / 256) {
                gpu.queue
                    .write_buffer(&self.buffers.tiles, 0, bytemuck::cast_slice(batch));
                let size = (batch.len() * 256 * size_of::<Instance>()) as u64;
                let copy = buffer(
                    &gpu.device,
                    "baked plants",
                    size + 4,
                    wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                );
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                encoder.clear_buffer(&self.buffers.counters, 0, None);
                let mut pass = encoder.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.grow.grow);
                pass.set_bind_group(0, &self.grow.frame, &[]);
                pass.set_bind_group(1, &self.maps, &[]);
                pass.set_bind_group(2, &self.rules, &[]);
                pass.dispatch_workgroups(batch.len() as u32, 1, 1);
                drop(pass);
                encoder.copy_buffer_to_buffer(&self.buffers.instances, 0, &copy, 0, size);
                encoder.copy_buffer_to_buffer(&self.buffers.counters, 0, &copy, size, 4);
                encoder.map_buffer_on_submit(&copy, wgpu::MapMode::Read, .., |_| {});
                gpu.queue.submit([encoder.finish()]);
                gpu.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .map_err(|e| e.to_string())?;
                let bytes = copy.get_mapped_range(..).map_err(|e| e.to_string())?;
                let count = u32::from_le_bytes(bytes[size as usize..].try_into().unwrap()) as usize;
                instances.extend_from_slice(bytemuck::cast_slice(
                    &bytes[..count * size_of::<Instance>()],
                ));
            }
        }
        let wild = scene
            .plantings
            .iter()
            .filter(|p| p.visible)
            .flat_map(|p| p.mix.iter().map(|it| it.asset.as_str()));
        let placed = scene
            .objects
            .iter()
            .map(|o| o.asset.as_str())
            .filter(|key| library::scanned(key).is_none());
        let gardens = towns.gardens().chain(towns.boulevards()).map(|p| p.asset);
        let missing = wild
            .chain(placed)
            .chain(gardens)
            .filter(|key| !self.models.forms.iter().any(|f| f.asset == *key))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(str::to_owned)
            .collect();
        Ok(BakedPlants {
            instances,
            thinned,
            missing,
        })
    }

    /// Starts to grow what belongs to these groups within `reach` of a place as the
    /// last frame's rules have it, whatever the camera sees: for the physics
    /// around somebody playing. [`Plants::gathered`] has it a frame or two later.
    pub fn gather(&self, gpu: &Gpu, scene: &Scene, place: Vec2, reach: f32, groups: &[Group]) -> Option<Gathering> {
        let has = |id: Id| {
            let planting = scene.plantings.iter().find(|it| it.id == id && it.visible);
            planting.is_some_and(|it| {
                it.mix.iter().any(|share| find_built_in(&share.asset).is_some_and(|it| groups.contains(&it.group)))
            })
        };
        let mut tiles = Vec::new();
        for (planting, shown) in self.shown.iter().enumerate().filter(|(_, it)| has(it.id)) {
            let side = CELLS * shown.data.cell;
            let low = ((place - reach) / side).floor();
            let high = ((place + reach) / side).floor();
            for z in low.y as i32..=high.y as i32 {
                for x in low.x as i32..=high.x as i32 {
                    tiles.push(Tile { x, z, planting: planting as u32, views: 1 << VIEWS });
                }
            }
        }
        if tiles.is_empty() {
            return None;
        }
        tiles.truncate(MOST_INSTANCES as usize / 256);
        gpu.queue.write_buffer(&self.buffers.tiles, 0, bytemuck::cast_slice(&tiles));
        let size = (tiles.len() * 256 * size_of::<Instance>()) as u64;
        let copy = buffer(
            &gpu.device,
            "plants around the player",
            size + 4,
            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        );
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.clear_buffer(&self.buffers.counters, 0, None);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.grow.grow);
        pass.set_bind_group(0, &self.grow.frame, &[]);
        pass.set_bind_group(1, &self.maps, &[]);
        pass.set_bind_group(2, &self.rules, &[]);
        pass.dispatch_workgroups(tiles.len() as u32, 1, 1);
        drop(pass);
        encoder.copy_buffer_to_buffer(&self.buffers.instances, 0, &copy, 0, size);
        encoder.copy_buffer_to_buffer(&self.buffers.counters, 0, &copy, size, 4);
        let ready = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let done = ready.clone();
        encoder.map_buffer_on_submit(&copy, wgpu::MapMode::Read, .., move |_| {
            done.store(true, std::sync::atomic::Ordering::Release);
        });
        gpu.queue.submit([encoder.finish()]);
        Some(Gathering { copy, size, ready })
    }

    /// What [`Plants::gather`] grew, once the GPU is done with it, with the form of each.
    pub fn gathered(&self, gpu: &Gpu, gathering: &Gathering) -> Option<Vec<(Instance, &Form)>> {
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        if !gathering.ready.load(std::sync::atomic::Ordering::Acquire) {
            return None;
        }
        let bytes = gathering.copy.get_mapped_range(..).ok()?;
        let size = gathering.size as usize;
        let count = u32::from_le_bytes(bytes[size..size + 4].try_into().ok()?) as usize;
        let count = count.min(size / size_of::<Instance>());
        let instances: &[Instance] = bytemuck::cast_slice(&bytes[..count * size_of::<Instance>()]);
        let forms = &self.models.forms;
        Some(
            instances
                .iter()
                .filter_map(|it| Some((*it, forms.get(it.model as usize)?)))
                .collect(),
        )
    }

    fn placements(&self, scene: &Scene, heights: &HeightField, towns: &Towns) -> Vec<Instance> {
        let mut instances = Vec::with_capacity(scene.objects.len());
        for object in &scene.objects {
            let forms = self.models.forms.iter().enumerate();
            let forms: Vec<usize> = forms
                .filter(|(_, form)| form.asset == object.asset)
                .map(|(index, _)| index)
                .collect();
            if forms.is_empty() {
                continue;
            }
            let chosen = forms[object.form as usize % forms.len()];
            let place = object.place;
            let ground = heights.height(place.x, place.y);
            instances.push(Instance {
                position: vec3(place.x, ground + object.above, place.y),
                scale: object.scale,
                turn: turn(object.turn).to_array(),
                model: chosen as u32,
                tone: 0.5,
                phase: (place.x * 0.13 + place.y * 0.29).rem_euclid(1.0),
                limit: 0.0,
            });
        }
        // What people have planted in their gardens.
        let mut known: HashMap<&str, Vec<u32>> = HashMap::new();
        for (form, index) in self.models.forms.iter().zip(0..) {
            known.entry(form.asset.as_str()).or_default().push(index);
        }
        // The shrubs of a boulevard are seen from further away than a garden.
        let gardens = towns.gardens().map(|it| (it, 0.8));
        let far = |it: &studio_town::Plant| if find_built_in(it.asset).is_some_and(|it| it.group == Group::Grass) { 2.0 } else { 3.2 };
        for (plant, limit) in gardens.chain(towns.boulevards().iter().map(|it| (it, far(it)))) {
            let Some(forms) = known.get(plant.asset) else {
                continue;
            };
            instances.push(Instance {
                position: plant.place,
                scale: plant.scale,
                turn: Quat::from_rotation_y(plant.turn).to_array(),
                model: forms[plant.form as usize % forms.len()],
                tone: (plant.form as f32 * 0.618).fract(),
                phase: (plant.place.x * 0.13 + plant.place.z * 0.29).rem_euclid(1.0),
                limit,
            });
        }
        instances
    }

    /// The squares of ground to go through, with the views that each can be seen
    /// in. Those near the camera come first.
    fn tiles(&self, heights: &HeightField, eye: Vec3, sides: &[[Vec4; 6]; VIEWS]) -> Vec<Tile> {
        let mut tiles = Vec::new();
        let half = 0.5 * heights.size();
        let eye_at = vec2(eye.x, eye.z);
        for (planting, shown) in (0..).zip(&self.shown) {
            let start = tiles.len();
            let data = &shown.data;
            let side = data.cell * CELLS;
            let low = (eye_at - data.reach).max(Vec2::splat(-half));
            let high = (eye_at + data.reach).min(Vec2::splat(half));
            if low.cmpge(high).any() {
                continue;
            }
            let cell = |metres: f32| (metres / side).floor() as i32;
            for z in cell(low.y)..=cell(high.y) {
                for x in cell(low.x)..=cell(high.x) {
                    let from = vec2(x as f32, z as f32) * side;
                    let to = from + side;
                    if eye_at.distance(eye_at.clamp(from, to)) > data.reach {
                        continue;
                    }
                    let stray = STRAY * data.cell;
                    let (floor, top) = heights.range_between(from - stray, to + stray);
                    if top < shown.heights.0 || floor > shown.heights.1 {
                        continue;
                    }
                    let spread = shown.tallest * 0.6 + stray;
                    let low = vec3(from.x - spread, floor - 1.0, from.y - spread);
                    let high = vec3(to.x + spread, top + shown.tallest, to.y + spread);
                    if eye.distance(eye.clamp(low, high)) > data.reach {
                        continue;
                    }
                    let throws = |view: usize| view == 0 || shown.throws[self.classes[view - 1]];
                    let views = (0..VIEWS).filter(|&view| throws(view) && touches(&sides[view], low, high));
                    let views = views.fold(0, |views, view| views | 1 << view);
                    if views != 0 {
                        tiles.push(Tile {
                            x,
                            z,
                            planting,
                            views,
                        });
                    }
                }
            }
            let distance = |tile: &Tile| {
                let middle = (vec2(tile.x as f32, tile.z as f32) + 0.5) * side;
                middle.distance_squared(eye_at)
            };
            tiles[start..].sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        }
        tiles
    }

    fn prepare_groups(&mut self, gpu: &Gpu, terrain: &Terrain, roads: &Lists, towns: &Towns) {
        let device = &gpu.device;
        let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        if self.known.heights.as_ref() != Some(terrain.height_map()) {
            self.known.heights = Some(terrain.height_map().clone());
            self.maps = None;
        }
        if self.known.roads.as_ref() != Some(&roads.pieces) {
            self.known.roads = Some(roads.pieces.clone());
            self.maps = None;
        }
        use wgpu::BindingResource::{Sampler, TextureView};
        if self.maps.is_none() {
            let (heights, surface) = (view(terrain.height_map()), view(terrain.surface_map()));
            let (lakes, pages) = (view(&self.lakes), self.atlas.view());
            let erosion = view(terrain.erosion_maps());
            let group = |fields: &wgpu::Texture| {
                group_of(
                    device,
                    &self.grow.maps_layout,
                    &[
                        TextureView(&heights),
                        TextureView(&surface),
                        Sampler(&self.surface_sampler),
                        TextureView(&lakes),
                        TextureView(&pages),
                        roads.pieces.as_entire_binding(),
                        roads.tiles.as_entire_binding(),
                        roads.falls.as_entire_binding(),
                        TextureView(&erosion),
                        TextureView(&view(&towns.map)),
                        TextureView(&view(fields)),
                    ],
                )
            };
            (self.maps, self.maps_for_fields) =
                (Some(group(&self.fields)), Some(group(&self.no_fields)));
        }
        let b = &self.buffers;
        if self.rules.is_none() {
            let all = [
                &b.growth,
                &b.plantings,
                &self.models.table,
                &b.tiles,
                &b.choices,
                &b.places,
                &b.objects,
                &b.instances,
                &b.uses,
                &b.counters,
                &b.felled,
            ];
            let all = all.map(wgpu::Buffer::as_entire_binding);
            self.rules = Some(group_of(device, &self.grow.rules_layout, &all));
        }
        if self.grow.arrange_group.is_none() {
            let parts = [
                (0, &b.growth),
                (1, &self.models.versions),
                (2, &b.counters),
                (3, &b.order),
                (4, &b.draws),
                (5, &b.groups),
            ];
            let layout = self.grow.arrange.get_bind_group_layout(0);
            self.grow.arrange_group = Some(numbered_group(device, &layout, &parts));
            let parts = [
                (0, &b.growth),
                (2, &b.counters),
                (3, &b.order),
                (6, &b.uses),
                (7, &b.sorted),
            ];
            let layout = self.grow.sort.get_bind_group_layout(0);
            self.grow.sort_group = Some(numbered_group(device, &layout, &parts));
        }
    }
}

/// How an object is turned: see [`Object::turn`].
pub fn turn(degrees: Vec3) -> Quat {
    let angles = degrees.map(f32::to_radians);
    // Seen from above, clockwise is the negative way around the vertical axis.
    Quat::from_euler(EulerRot::YXZ, -angles.y, angles.x, -angles.z)
}

/// How far away a form is still shown at its usual size, in metres. Trees end
/// where the ground takes on the looks of their crowns: see ground.wgsl.
fn reach(form: &Form) -> f32 {
    /// Behind that the mist hides them. A mountain whose trees can be counted looks close.
    const TREES_END: f32 = 1900.0;
    let tall = form.high[1] - form.low[1];
    let group = find_built_in(&form.asset).map_or(Group::Imported, |it| it.group);
    match group {
        _ if form.sheet.is_some() => (tall * 170.0).min(TREES_END),
        Group::Grass => (30.0 + 60.0 * tall).min(75.0),
        Group::Plants => (30.0 + 60.0 * tall).min(150.0),
        _ => (60.0 + 250.0 * tall).min(TREES_END),
    }
}

/// The side of a shadow map's view that faces the sun. What stands further
/// that way throws its shadow somewhere else, unless it is a mountain.
pub fn sunward(cascade: &Cascade) -> Vec4 {
    /// How tall whatever throws them may be, in metres, and how long their shadows get at least and
    /// at most: those of a low sun are many times as long as a tree is tall.
    const TALL: f32 = 30.0;
    const LONGEST: (f32, f32) = (180.0, 500.0);
    let radius = 0.5 * cascade.texel * SHADOW_SIZE as f32;
    let high = cascade.matrix.row(2).truncate().normalize_or_zero().y.abs();
    let longest = (TALL / high.max(1e-3)).clamp(LONGEST.0, LONGEST.1);
    let nearest = (Cascade::BEHIND - longest) / (Cascade::BEHIND + 2.0 * radius);
    let plane = cascade.matrix.row(2) - Vec4::W * nearest;
    plane / plane.truncate().length().max(1e-9)
}

fn touches(sides: &[Vec4; 6], low: Vec3, high: Vec3) -> bool {
    sides.iter().all(|side| {
        let furthest = Vec3::select(side.truncate().cmpgt(Vec3::ZERO), high, low);
        side.dot(furthest.extend(1.0)) >= 0.0
    })
}

/// The height of the water over every part of the world, and far below
/// everything where there is no lake.
fn lake_map(gpu: &Gpu, pools: &[Pool], size: f32) -> wgpu::Texture {
    let side: usize = if pools.is_empty() { 1 } else { 1024 };
    let mut heights = vec![-1.0e6_f32; side * side];
    let at = |metres: f32| {
        let at = (metres / size + 0.5) * side as f32;
        (at.max(0.0) as usize).min(side - 1)
    };
    for pool in pools {
        for [low, high] in &pool.strips {
            for z in at(low.y)..=at(high.y) {
                for x in at(low.x)..=at(high.x) {
                    let height = &mut heights[z * side + x];
                    *height = height.max(pool.surface);
                }
            }
        }
    }
    gpu.device.create_texture_with_data(
        &gpu.queue,
        &wgpu::TextureDescriptor {
            label: Some("lakes"),
            size: wgpu::Extent3d {
                width: side as u32,
                height: side as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        Default::default(),
        bytemuck::cast_slice(&heights),
    )
}

impl Models {
    /// Nothing to draw, for when the library is missing.
    fn none(gpu: &Gpu) -> Self {
        let stack = Stack {
            side: 4,
            levels: 1,
            layers: 1,
        };
        let texture = || stacked(gpu, "nothing", wgpu::TextureFormat::Rgba8Unorm, stack);
        let textures = [texture(), texture(), texture(), texture()];
        Self::new(gpu, (Vec::new(), Vec::new()), &[0; 64], &[0; 6], textures)
    }

    fn load(gpu: &Gpu, mut packs: Vec<Pack<ModelIndex>>) -> Result<Self, String> {
        if !gpu.device.features().contains(
            wgpu::Features::TEXTURE_COMPRESSION_BC | wgpu::Features::INDIRECT_FIRST_INSTANCE,
        ) {
            return Err("this GPU can't draw plants".into());
        }
        let first = packs[0].about.clone();
        let whole = |stack: fn(&ModelIndex) -> Stack| Stack {
            layers: packs
                .iter()
                .map(|pack| stack(&pack.about).layers)
                .sum::<u32>()
                .max(1),
            ..stack(&first)
        };
        let (textures, sheets) = (whole(|it| it.textures), whole(|it| it.sheets));
        let same = |a: Stack, b: Stack| (a.side, a.levels) == (b.side, b.levels);
        let count: usize = packs.iter().map(|pack| pack.about.forms.len()).sum();
        let fits = packs
            .iter()
            .all(|pack| same(pack.about.textures, textures) && same(pack.about.sheets, sheets));
        if !fits || textures.side > 8192 || sheets.side > 8192 {
            return Err("the models were prepared by another version of the app".into());
        }
        if count > MODELS {
            return Err(format!("there are {count} models, more than {MODELS}"));
        }
        use wgpu::TextureFormat::{Bc5RgUnorm, Bc7RgbaUnorm, Bc7RgbaUnormSrgb};
        let stacks = [
            stacked(gpu, "plants, colours", Bc7RgbaUnormSrgb, textures),
            stacked(gpu, "plants, normals", Bc5RgUnorm, textures),
            stacked(gpu, "sheets, colours", Bc7RgbaUnormSrgb, sheets),
            stacked(gpu, "sheets, normals", Bc7RgbaUnorm, sheets),
        ];
        let (mut forms, mut corners, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        let (mut layer, mut sheet) = (0, 0);
        let mut portraits = Vec::new();
        for pack in &mut packs {
            let about = pack.about.clone();
            let (corner, index) = (corners.len() / size_of::<Packed>(), indices.len() / 4);
            let mut own: Vec<Packed> = bytemuck::pod_collect_to_vec(&pack.read(0)?);
            for corner in &mut own {
                corner.surface[0] += layer as u8;
            }
            corners.extend_from_slice(bytemuck::cast_slice(&own));
            indices.extend(pack.read(1)?);
            for mut form in about.forms {
                for span in &mut form.details {
                    span.corner += corner as u32;
                    span.solid[0] += index as u32;
                    span.cutout[0] += index as u32;
                }
                if let Some(view) = &mut form.sheet {
                    view.layer += sheet;
                }
                forms.push(form);
            }
            let colour = (Format::Colour, Format::Pair);
            let parts = [
                (0, about.textures.layers, layer, colour),
                (
                    2,
                    about.sheets.layers,
                    sheet,
                    (Format::Colour, Format::Numbers),
                ),
            ];
            let mut block = 2;
            for (stack, layers, first, formats) in parts {
                for own in 0..layers {
                    for (texture, format) in [(stack, formats.0), (stack + 1, formats.1)] {
                        let blocks = pack.read(block)?;
                        crate::surfaces::upload(
                            gpu,
                            &stacks[texture],
                            first + own,
                            format,
                            &blocks,
                        )?;
                        block += 1;
                    }
                    // Lets go of the copies, so that they don't pile up in memory.
                    gpu.queue.submit([]);
                    gpu.device
                        .poll(wgpu::PollType::wait_indefinitely())
                        .map_err(|error| error.to_string())?;
                }
            }
            for asset in about.portraits {
                portraits.push(Portrait {
                    asset,
                    side: library::PORTRAIT,
                    pixels: pack.read(block)?,
                });
                block += 1;
            }
            layer += about.textures.layers;
            sheet += about.sheets.layers;
        }
        let indices: Vec<u32> = bytemuck::pod_collect_to_vec(&indices);
        let side = library::PORTRAIT as usize;
        if portraits
            .iter()
            .any(|it| it.pixels.len() != side * side * 4)
        {
            return Err("the models were prepared by another version of the app".into());
        }
        Ok(Self::new(
            gpu,
            (forms, portraits),
            &corners,
            &indices,
            stacks,
        ))
    }

    fn new(
        gpu: &Gpu,
        (forms, portraits): (Vec<Form>, Vec<Portrait>),
        corners: &[u8],
        indices: &[u32],
        textures: [wgpu::Texture; 4],
    ) -> Self {
        let mut table = [Model::zeroed(); MODELS];
        let mut versions = vec![Version::default(); MODELS * 3];
        // The square of a picture comes behind all other triangles.
        let mut indices = indices.to_vec();
        let square = indices.len() as u32;
        indices.extend([0, 1, 2, 0, 2, 3]);
        // And behind that the blades of a tuft, whose corners blades.wgsl makes from their
        // numbers alone: two at the root, two half way up, and the tip. From close by a blade is
        // a strip with a bend in it, and from further away a triangle.
        let bent = indices.len() as u32;
        indices.extend((0..MOST_BLADES).flat_map(|blade| [0, 1, 2, 1, 3, 2, 2, 3, 4].map(|corner| blade * 5 + corner)));
        let straight = indices.len() as u32;
        indices.extend((0..MOST_BLADES).flat_map(|blade| [0, 1, 4].map(|corner| blade * 5 + corner)));
        let mut close: [[Vec<u64>; 2]; 2] = Default::default();
        let mut tufts: Vec<Range<u32>> = Vec::new();
        for (index, form) in forms.iter().enumerate() {
            table[index] = model(form);
            for (slot, span) in versions[index * 3..].iter_mut().zip(&form.details) {
                *slot = Version {
                    corner: span.corner as i32,
                    solid: span.solid,
                    cutout: span.cutout,
                };
            }
            if let Some([most, ..]) = tuft(&form.asset) {
                let blades = [1.0, FEWER_BLADES[0], FEWER_BLADES[1]].map(|share| (most.min(MOST_BLADES as f32) * share).round() as u32);
                let parts = [(bent, 9 * blades[0]), (straight, 3 * blades[1]), (straight, 3 * blades[2])];
                for (slot, (first, count)) in versions[index * 3..].iter_mut().zip(parts) {
                    *slot = Version { corner: 0, solid: [first, count], cutout: [0; 2] };
                }
                match tufts.last_mut().filter(|it| it.end == index as u32) {
                    Some(run) => run.end += 1,
                    None => tufts.push(index as u32..index as u32 + 1),
                }
            }
            // Lamp draws use mesh vertices, never the generated blade indices.
            if table[index].blades[0] > 0.0 {
                continue;
            }
            for (class, close) in close.iter_mut().enumerate() {
                let usual = table[index].shadows[class] as usize;
                // Trees close to the camera throw the shadows of the version that it sees. See
                // `show` in grow.wgsl.
                let thrown = if class == 0 && usual == 1 { 0..3 } else { usual..usual + 1 };
                for version in thrown {
                    let Some(it) = versions.get(index * 3 + version).filter(|_| version < 3) else { continue };
                    let at = |first: usize| ((first + index * 3 + version) * 20) as u64;
                    close[0].extend((it.solid[1] > 0).then(|| at(0)));
                    close[1].extend((it.cutout[1] > 0).then(|| at(3 * MODELS)));
                }
            }
        }
        let device = &gpu.device;
        let init = |label, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        use wgpu::BufferUsages as Usage;
        Self {
            corners: init("corners of plants", corners, Usage::VERTEX),
            indices: init(
                "triangles of plants",
                bytemuck::cast_slice(&indices),
                Usage::INDEX,
            ),
            table: init("models", bytemuck::cast_slice(&table), Usage::UNIFORM),
            versions: init("versions", bytemuck::cast_slice(&versions), Usage::STORAGE),
            textures: textures.map(|texture| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                })
            }),
            forms,
            portraits,
            square,
            close,
            tufts,
        }
    }
}

/// Which version of a form throws the shadows in the maps of each class, or [`NONE`].
fn shadows(form: &Form) -> [u32; BARE + 1] {
    let group = find_built_in(&form.asset).map_or(Group::Imported, |it| it.group);
    let versions = match group {
        // The coarsest rice mesh or a sparse set of straight blades.
        Group::Grass => [2, NONE, NONE, NONE],
        _ if form.sheet.is_some() => [1, 2, 3, NONE],
        _ if form.high[1] - form.low[1] > 1.0 => [2, 2, NONE, NONE],
        _ => [2, NONE, NONE, NONE],
    };
    let last = form.details.len() as u32 - 1;
    versions.map(|version| if version <= 2 { version.min(last) } else { version })
}

/// How many pixels high a plant has to be for each of its versions.
fn needs(form: &Form) -> [f32; 4] {
    // A triangle should cover some pixels, or it costs more than it shows.
    let by_triangles = |span: &library::Span| (40.0 * ((span.solid[1] + span.cutout[1]) / 3) as f32).sqrt();
    let mut needs = [0.0; 4];
    for (need, span) in needs.iter_mut().zip(&form.details) {
        *need = by_triangles(span);
    }
    match (&form.sheet, form.asset.as_str()) {
        _ if tuft(&form.asset).is_some() => [TUFT_NEEDS[0], TUFT_NEEDS[1], 0.0, 0.0],
        // The second version of a tree has flat leaves, which shows until they are small. A
        // picture is only as good as that once it is no larger on the screen than it is itself. The
        // third version is for shadows alone.
        (Some(view), _) => {
            let pictured = library::PICTURE as f32 * (form.high[1] - form.low[1]) / (2.0 * view.radius);
            [(0.6 * needs[0]).max(1.3 * pictured), pictured, pictured, 0.0]
        }
        // The second version of a shrub has all of its leaves, too.
        (None, "shrub") => [130.0, 28.0, 0.0, 0.0],
        _ => needs,
    }
}

/// What the shaders know about a form.
fn model(form: &Form) -> Model {
    let (low, high) = (Vec3::from(form.low), Vec3::from(form.high));
    let centre = 0.5 * (low + high);
    let height = (high.y - low.y).max(0.01);
    let blades = tuft(&form.asset);
    Model {
        centre,
        radius: 0.5 * low.distance(high),
        height,
        sheet: form.sheet.map_or(-1.0, |view| view.layer as f32),
        sheet_radius: form.sheet.map_or(0.0, |view| view.radius),
        versions: form.details.len() as u32,
        sheet_centre: form.sheet.map_or(centre, |view| view.centre.into()),
        reach: reach(form),
        needs: needs(form),
        shadows: shadows(form),
        blades: blades.unwrap_or_default(),
    }
}

fn stacked(gpu: &Gpu, label: &str, format: wgpu::TextureFormat, stack: Stack) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: stack.side,
            height: stack.side,
            depth_or_array_layers: stack.layers,
        },
        mip_level_count: stack.levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

impl Buffers {
    fn new(device: &wgpu::Device) -> Self {
        use wgpu::BufferUsages as Usage;
        let storage = |label, count: usize, each: usize| {
            buffer(
                device,
                label,
                (count * each) as u64,
                Usage::STORAGE | Usage::COPY_DST,
            )
        };
        Self {
            growth: buffer(
                device,
                "growth",
                size_of::<Growth>() as u64,
                Usage::UNIFORM | Usage::COPY_DST,
            ),
            plantings: storage("plantings", 1, 256),
            tiles: storage("tiles", MOST_TILES, size_of::<Tile>()),
            choices: storage("choices", 1, 256),
            places: storage("painted places", 1, 256),
            objects: storage("objects", 64, size_of::<Instance>()),
            instances: buffer(device, "plants", MOST_INSTANCES as u64 * size_of::<Instance>() as u64,
                Usage::STORAGE | Usage::COPY_DST | Usage::COPY_SRC),
            uses: storage("uses of plants", MOST_USES as usize, 8),
            counters: buffer(
                device,
                "counters",
                ((4 + LISTS) * 4) as u64,
                Usage::STORAGE | Usage::COPY_DST | Usage::COPY_SRC,
            ),
            order: storage("order", 2 * LISTS, 4),
            sorted: storage("sorted plants", MOST_USES as usize, 4),
            draws: buffer(
                device,
                "draws",
                (VIEWS * DRAWS * 20) as u64,
                Usage::STORAGE | Usage::INDIRECT,
            ),
            groups: buffer(device, "groups", 12, Usage::STORAGE | Usage::INDIRECT),
            felled: buffer(device, "felled trees", size_of::<List>() as u64, Usage::UNIFORM | Usage::COPY_DST),
        }
    }
}

impl Passes {
    fn new(device: &wgpu::Device, frame: &wgpu::Buffer) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer = |binding, ty| {
            entry(
                binding,
                wgpu::BindingType::Buffer {
                    ty,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )
        };
        let texture = |binding, filterable, view_dimension| {
            entry(
                binding,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable },
                    view_dimension,
                    multisampled: false,
                },
            )
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        use wgpu::BufferBindingType::{Storage, Uniform};
        use wgpu::TextureViewDimension::{D2, D2Array};
        let (read, write) = (Storage { read_only: true }, Storage { read_only: false });
        let frame_layout = layout("frame", &[buffer(0, Uniform)]);
        let filtering = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let maps_layout = layout(
            "maps for growing",
            &[
                texture(0, false, D2),
                texture(1, true, D2),
                entry(2, filtering),
                texture(3, false, D2),
                texture(4, false, D2Array),
                buffer(5, read),
                buffer(6, read),
                buffer(7, read),
                texture(8, true, D2),
                texture(9, true, D2),
                texture(10, true, D2),
            ],
        );
        let rules_layout = layout(
            "rules for growing",
            &[
                buffer(0, Uniform),
                buffer(1, read),
                buffer(2, Uniform),
                buffer(3, read),
                buffer(4, read),
                buffer(5, read),
                buffer(6, read),
                buffer(7, write),
                buffer(8, write),
                buffer(9, write),
                buffer(10, Uniform),
            ],
        );
        let module = |label, source: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            })
        };
        let grow = module(
            "grow",
            wgsl!(
                "shaders/frame.wgsl",
                "shaders/wind.wgsl",
                "../../core/src/terrain/noise.wgsl",
                "../../core/src/terrain/pieces.wgsl",
                "shaders/noise.wgsl",
                "shaders/sward.wgsl",
                "shaders/growth.wgsl",
                "shaders/lookup.wgsl",
                "shaders/lots.wgsl",
                "shaders/paddies.wgsl",
                "shaders/grow.wgsl",
            ),
        );
        let arrange = module(
            "arrange",
            wgsl!(
                "shaders/growth.wgsl",
                "shaders/arrange.wgsl",
            ),
        );
        let grow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("grow"),
            bind_group_layouts: &[Some(&frame_layout), Some(&maps_layout), Some(&rules_layout)],
            immediate_size: 0,
        });
        let cover_map = layout(
            "cover",
            &[entry(
                0,
                wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    view_dimension: D2,
                },
            )],
        );
        let cover_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cover"),
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(&maps_layout),
                Some(&rules_layout),
                Some(&cover_map),
            ],
            immediate_size: 0,
        });
        let pipeline = |module, entry, layout| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout,
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            frame: group_of(device, &frame_layout, &[frame.as_entire_binding()]),
            grow: pipeline(&grow, "grow", Some(&grow_layout)),
            place: pipeline(&grow, "place", Some(&grow_layout)),
            cover: pipeline(&grow, "cover", Some(&cover_layout)),
            fields: pipeline(&grow, "fields", Some(&cover_layout)),
            tilled: pipeline(&grow, "tilled", Some(&cover_layout)),
            census: pipeline(&grow, "census", Some(&grow_layout)),
            arrange: pipeline(&arrange, "arrange", None),
            sort: pipeline(&arrange, "sort", None),
            arrange_group: None,
            sort_group: None,
            maps_layout,
            rules_layout,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Solid,
    /// Only finds out what is in front, where textures have holes.
    Covering,
    /// Draws what is in front.
    Shown,
    Shadow,
}

fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    targets: &Targets<'_>,
    vertex: &str,
    fragment: Option<&str>,
    kind: Kind,
) -> wgpu::RenderPipeline {
    let corners = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Packed>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Snorm8x4, 2 => Float16x2, 3 => Unorm8x4, 4 => Unorm8x4, 5 => Uint8x4
        ],
    })];
    // Pictures from all sides make their own corners, and so do blades of grass.
    let buffers: &[_] = if vertex.starts_with("sheet") || vertex.starts_with("blade") {
        &[]
    } else {
        &corners
    };
    let shadow = kind == Kind::Shadow;
    let target = [Some(wgpu::ColorTargetState {
        format: targets.light,
        blend: None,
        write_mask: if kind == Kind::Covering {
            wgpu::ColorWrites::empty()
        } else {
            wgpu::ColorWrites::ALL
        },
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(vertex),
        layout: Some(if shadow {
            targets.shadow
        } else {
            targets.scene
        }),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(vertex),
            compilation_options: Default::default(),
            buffers,
        },
        // Leaves are seen from both sides.
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: targets.depth,
            depth_write_enabled: Some(kind != Kind::Shown),
            // The camera's depth is reversed, a shadow map's is not.
            depth_compare: Some(match kind {
                Kind::Shadow => wgpu::CompareFunction::Less,
                Kind::Shown => wgpu::CompareFunction::Equal,
                Kind::Solid | Kind::Covering => wgpu::CompareFunction::Greater,
            }),
            stencil: Default::default(),
            bias: if shadow {
                wgpu::DepthBiasState {
                    constant: 1,
                    slope_scale: 1.5,
                    clamp: 0.0,
                }
            } else {
                Default::default()
            },
        }),
        multisample: wgpu::MultisampleState {
            count: if shadow { 1 } else { targets.samples },
            ..Default::default()
        },
        fragment: fragment.map(|entry| wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: if shadow { &[] } else { &target },
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn draw_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    (buffers, cover, fields): (&Buffers, &wgpu::Texture, &wgpu::Texture),
    models: &Models,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    use wgpu::BindingResource::{Sampler, TextureView};
    let [colours, normals, sheet_colours, sheet_normals] = &models.textures;
    group_of(
        device,
        layout,
        &[
            buffers.instances.as_entire_binding(),
            buffers.sorted.as_entire_binding(),
            models.table.as_entire_binding(),
            TextureView(colours),
            TextureView(normals),
            TextureView(sheet_colours),
            TextureView(sheet_normals),
            Sampler(sampler),
            TextureView(&cover.create_view(&Default::default())),
            TextureView(&fields.create_view(&Default::default())),
        ],
    )
}

/// A bind group whose resources are numbered from 0.
fn group_of(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<_> = resources
        .iter()
        .zip(0..)
        .map(|(resource, binding)| wgpu::BindGroupEntry {
            binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

fn numbered_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    buffers: &[(u32, &wgpu::Buffer)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = buffers
        .iter()
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}
