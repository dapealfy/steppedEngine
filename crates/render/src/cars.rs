//! Cars, and what has come off them. Every model lies on the GPU once, together with
//! simpler versions of it for further away. Each car says where its parts are and how far
//! its metal is bent: see cars.wgsl.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use half::f16;
use studio_assets::Format;
use studio_assets::cars::{CarPose, Corner, Model, NODES, Role, stuff};
use studio_assets::coarse::{Coarse, VERSIONS, coarser};
use studio_assets::garage::{Garage, SIDE, Size};
use studio_core::{Gpu, Lamp};
use wgpu::util::DeviceExt;

use crate::actors::Mover;
use crate::below::Stood;
use crate::frame::{Map, Volume};
use crate::heavens::share;
use crate::lamps::Shade;
use crate::plants::Targets;

/// So many bent cars can be shown at once, each with a grid of its own. Matches
/// cars.wgsl.
const GRIDS: usize = 32;
/// A simpler version may be off by so much of a pixel.
const UNSEEN: f32 = 0.6;
/// What the blue lights of the police shed.
const BLUE: Vec3 = Vec3::new(0.2, 6.0, 34.0);
/// So many models are made simpler at the same time. Each of them takes a lot of memory.
const HANDS: usize = 4;

/// Matches `Car` in cars.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct CarData {
    place: Mat4,
    low: Vec3,
    grid: f32,
    nodes: Vec3,
    parts: u32,
    paint: Vec4,
    lamps: Vec4,
    road: Vec4,
    siren: Vec4,
}

/// Matches `CarPart` in cars.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct PartData {
    rows: [Vec4; 3],
    state: Vec4,
    span: Vec4,
}

/// A model on the GPU, and how far off each version of it is, in metres.
struct Held {
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    parts: Vec<HeldPart>,
    bulbs: Vec<Bulb>,
    beacons: Vec<Beacon>,
    off: [f32; VERSIONS + 1],
}

/// Where a model shines from.
struct Bulb {
    /// The part that holds it.
    part: usize,
    place: Vec3,
    /// It lights the road ahead, or else it is red and shines behind the car.
    ahead: bool,
}

/// The middle of the lamps on each side of a model, ahead and behind.
fn bulbs_of(model: &Model) -> Vec<Bulb> {
    let mut found: Vec<Bulb> = Vec::new();
    for (stuff, ahead) in [(stuff::HEAD, true), (stuff::TAIL, false)] {
        for side in [-1.0, 1.0] {
            let own = |it: &&Corner| it.look[0] == stuff && it.position[0] * side >= 0.0;
            let Some(one) = model.corners.iter().find(own) else { continue };
            let places = model.corners.iter().filter(own).map(|it| Vec3::from(it.position));
            let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(at), high.max(at)));
            // Just in front of the glass.
            let place = (0.5 * (low + high)).with_z(if ahead { high.z + 0.05 } else { low.z - 0.05 });
            // The search light of a helicopter looks down. The game aims what that one sheds.
            let looks: Vec3 = model.corners.iter().filter(own).map(|it| Vec3::from_slice(&it.normal.map(f32::from))).sum();
            if ahead && looks.normalize_or_zero().y < -0.45 {
                continue;
            }
            // A scooter has one in the middle.
            if !found.iter().any(|it| it.ahead == ahead && it.place.distance(place) < 0.35) {
                found.push(Bulb { part: usize::from(one.look[1]), place, ahead });
            }
        }
    }
    found
}

/// The corners of a model, where those of its front lamps know the middle of the glass that they
/// belong to instead of how rough it is: how far to the left and up it is, in centimetres above
/// -128. Matches cars.wgsl.
fn with_bulbs(model: &Model) -> Vec<Corner> {
    let mut corners = model.corners.clone();
    let of_lamp = |it: &u32| model.corners[*it as usize].look[0] == stuff::HEAD;
    // Corners in one place belong together, and so do those of a triangle.
    let mut places: HashMap<[i32; 3], usize> = HashMap::new();
    let mut joined: Vec<usize> = Vec::new();
    let mut lens: Vec<(u32, usize)> = Vec::new();
    fn first(joined: &mut [usize], mut it: usize) -> usize {
        while joined[it] != it {
            joined[it] = joined[joined[it]];
            it = joined[it];
        }
        it
    }
    for trio in model.indices.chunks_exact(3).filter(|it| it.iter().all(of_lamp)) {
        let own = [0, 1, 2].map(|it| {
            let place = model.corners[trio[it] as usize].position.map(|it| (it * 2000.0).round() as i32);
            *places.entry(place).or_insert_with(|| {
                joined.push(joined.len());
                joined.len() - 1
            })
        });
        for other in [own[1], own[2]] {
            let (a, b) = (first(&mut joined, own[0]), first(&mut joined, other));
            joined[b] = a;
        }
        lens.extend(trio.iter().copied().zip(own));
    }
    let mut spans: HashMap<usize, (Vec3, Vec3)> = HashMap::new();
    for &(corner, place) in &lens {
        let at = Vec3::from(model.corners[corner as usize].position);
        let span = spans.entry(first(&mut joined, place)).or_insert((at, at));
        *span = (span.0.min(at), span.1.max(at));
    }
    for &(corner, place) in &lens {
        let (low, high) = spans[&first(&mut joined, place)];
        let middle = 50.0 * (low + high) + 128.0;
        let [.., x, y] = &mut corners[corner as usize].look;
        (*x, *y) = (middle.x.round().clamp(0.0, 255.0) as u8, middle.y.round().clamp(0.0, 255.0) as u8);
    }
    corners
}

/// A blue light of the police.
#[derive(Clone, Copy)]
struct Beacon {
    /// The part that holds it.
    part: usize,
    place: Vec3,
    /// Whether it flashes in the turn of those on the left, of those on the right, or in both.
    turn: u8,
}

/// The blue lights of a model that light what is around it: one for each turn, or only the one
/// that flashes in both.
fn beacons_of(model: &Model) -> Vec<Beacon> {
    let all = stuff::TURNS.iter().filter_map(|&turn| {
        let own = |it: &&Corner| it.look[0] == stuff::SIREN && it.look[2] == turn;
        let part = usize::from(model.corners.iter().find(own)?.look[1]);
        let places = model.corners.iter().filter(own).map(|it| Vec3::from(it.position));
        let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), at| (low.min(at), high.max(at)));
        Some(Beacon { part, place: 0.5 * (low + high) + Vec3::Y * 0.12, turn })
    });
    let all: Vec<Beacon> = all.collect();
    all.iter().find(|it| it.turn == stuff::TURNS[2]).map_or_else(|| all.clone(), |it| vec![*it])
}

/// How bright a blue light is at a time, from 0 to 1, if it is on: two short flashes on the left,
/// and then two on the right. `later` tells one car from another. Matches cars.wgsl.
fn flash(time: f32, later: f32, turn: u8) -> f32 {
    let at = (time / ROUND + later).fract();
    let half = if turn == stuff::TURNS[2] { (2.0 * at).fract() } else { 2.0 * (at + 0.5 * f32::from(turn)).fract() };
    f32::from(half < 0.24 || (0.38..0.62).contains(&half))
}

/// How long it takes until it is the turn of the same side again, in seconds.
const ROUND: f32 = 0.86;

struct HeldPart {
    /// Its indices in every version, beginning with the finest.
    ranges: [Range<u32>; VERSIONS + 1],
    /// Or a rotor that turns: one sees through both.
    glass: bool,
    /// Nobody sees it: it closes a boat, so that no sea is drawn inside.
    lid: bool,
    /// Which wheel it is. Those are too hard to bend.
    wheel: Option<usize>,
    low: Vec3,
    high: Vec3,
}

/// What a lamp of a car sheds, unless it is off or broken.
fn shines(bulb: &Bulb, pose: &CarPose) -> Option<Lamp> {
    let part = pose.parts.get(bulb.part)?.as_ref().filter(|it| it.broken < 0.9)?;
    let [ahead, behind, ..] = pose.lamps;
    // As cars.wgsl has it for the glass.
    let power = if bulb.ahead { ahead } else { behind.max(0.5 * ahead) };
    let to_world = pose.now * part.moved;
    let place = to_world.transform_point3(bulb.place);
    let way = |ahead: f32, up: f32| to_world.transform_vector3(Vec3::new(0.0, up, ahead)).normalize_or(Vec3::NEG_Y);
    let lamp = if bulb.ahead {
        // It lights some 45 m of road. Further on the light of the night outshines it.
        Lamp { cone: Some((way(1.0, -0.06), 0.52)), haze: 0.0, ..Lamp::new(place, Vec3::new(1.0, 0.92, 0.78) * 7.0 * power, 90.0) }
    } else {
        Lamp { cone: Some((way(-1.0, -0.15), 1.35)), haze: 0.25, ..Lamp::new(place, Vec3::new(1.0, 0.045, 0.02) * 5.0 * power, 6.5) }
    };
    (power > 0.0).then_some(lamp)
}

/// A lamp that reaches less far, by so large a share, but lights what is close to it as before.
fn shorter(lamp: &Lamp, less: f32) -> Lamp {
    Lamp { reach: lamp.reach * (1.0 - less), colour: lamp.colour * (1.0 + less), ..*lamp }
}

/// Something to draw in this frame.
struct Drawn {
    model: usize,
    /// The numbers of its parts that are there, everything but the glass.
    solid: Vec<usize>,
    /// Each sheet of glass, and where its middle is.
    panes: Vec<(usize, Vec3)>,
    /// What closes it, if it is an open boat.
    lids: Vec<usize>,
    /// Its metal is bent, which takes more triangles to show.
    bent: bool,
    /// Which version of it is shown.
    version: usize,
    /// And which one casts its shadow, in the two finest maps of the sun and those of lamps,
    /// and in all others.
    shade: [usize; 2],
    /// A box around it in the world.
    low: Vec3,
    high: Vec3,
}

/// Which car a grid belongs to, as of which version, and when it was last shown.
#[derive(Clone, Copy, Debug, Default)]
struct Grid {
    key: u32,
    version: u32,
    shown: u64,
}

/// The pictures of all models.
struct Pictures {
    colours: wgpu::TextureView,
    normals: wgpu::TextureView,
    surfaces: wgpu::TextureView,
}

impl Pictures {
    /// Loads every page of a garage.
    fn load(gpu: &Gpu, garage: &mut Garage) -> Result<Self, String> {
        if !gpu.device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
            return Err("this GPU can't read compressed textures".into());
        }
        let count = garage.pages() as u32;
        let texture = |label, format| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: count },
                mip_level_count: SIDE.ilog2() + 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let maps = [
            (texture("cars, colours", wgpu::TextureFormat::Bc7RgbaUnormSrgb), Format::Colour),
            (texture("cars, normals", wgpu::TextureFormat::Bc5RgUnorm), Format::Pair),
            (texture("cars, surfaces", wgpu::TextureFormat::Bc7RgbaUnorm), Format::Numbers),
        ];
        for page in 0..count {
            for ((texture, format), blocks) in maps.iter().zip(garage.page(page as usize)?) {
                crate::surfaces::upload(gpu, texture, page, *format, &blocks)?;
            }
            // Lets go of the copies, so that not all of them pile up in memory.
            gpu.queue.submit([]);
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|error| error.to_string())?;
        }
        let [colours, normals, surfaces] = maps.map(|it| array_view(&it.0));
        Ok(Self { colours, normals, surfaces })
    }
}

pub struct Cars {
    layout: wgpu::BindGroupLayout,
    scene: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    pane: wgpu::RenderPipeline,
    lid: wgpu::RenderPipeline,
    models: Vec<Held>,
    pictures: Pictures,
    grid_map: wgpu::Texture,
    grids: [Grid; GRIDS],
    smooth: wgpu::Sampler,
    sharp: wgpu::Sampler,
    cars: wgpu::Buffer,
    parts: wgpu::Buffer,
    group: wgpu::BindGroup,
    drawn: Vec<Drawn>,
    movers: Vec<Mover>,
    /// Those that stand on their wheels, and so darken the ground below them.
    stood: Vec<Stood>,
    /// The lamps of each car that are on, and all that they shed, as the camera sees it.
    burning: Vec<Vec<Lamp>>,
    /// Their blue lights, by how much later than others each flashes, and in whose turn.
    flashing: Vec<(Lamp, f32, u8)>,
    pub lamps: Vec<Lamp>,
    frame: u64,
}

impl Cars {
    /// The layouts are those of the frame, the maps of the terrain, the light, and
    /// what stands in its place in shadow passes.
    pub fn new(gpu: &Gpu, [frame, terrain, light, nothing]: [&wgpu::BindGroupLayout; 4], targets: &Targets<'_>) -> Self {
        let device = &gpu.device;
        let layout = layout(device);
        let groups = |label, third| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(frame), Some(terrain), Some(third), Some(&layout)],
                immediate_size: 0,
            })
        };
        let (scene, shadow) = (groups("cars", light), groups("shadows of cars", nothing));
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/noise.wgsl",
            "shaders/gloss.wgsl",
            "shaders/cars.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cars"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let corners = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Snorm16x4, 2 => Unorm16x2, 3 => Unorm8x4, 4 => Uint8x4
            ],
        })];
        let pipeline = |label, layout, vertex, fragment: Option<(&str, wgpu::ColorTargetState)>, depth, samples| {
            let colours = fragment.map(|(entry, target)| (entry, [Some(target)]));
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &corners,
                },
                // One sees many parts from behind, through windows and once they are off.
                primitive: Default::default(),
                depth_stencil: Some(depth),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: colours.as_ref().map(|(entry, targets)| wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // The camera's depth is reversed, a shadow map's is not.
        let depth = |write, compare, bias| wgpu::DepthStencilState {
            format: targets.depth,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias,
        };
        let shadow_bias = wgpu::DepthBiasState { constant: 1, slope_scale: 1.5, clamp: 0.0 };
        use wgpu::CompareFunction::{Greater, Less};
        // Glass covers what lies behind it, but leaves the marks in the alpha alone.
        let over = wgpu::BlendState {
            color: wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING.color,
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let glazed = wgpu::ColorTargetState {
            format: targets.light,
            blend: Some(over),
            write_mask: wgpu::ColorWrites::ALL,
        };
        let plain = |label, format, texel: [u8; 4]| {
            let texture = device.create_texture_with_data(
                &gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d::default(),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &texel,
            );
            array_view(&texture)
        };
        let pictures = Pictures {
            colours: plain("cars, colours", wgpu::TextureFormat::Rgba8UnormSrgb, [255; 4]),
            normals: plain("cars, normals", wgpu::TextureFormat::Rgba8Unorm, [128, 128, 255, 255]),
            surfaces: plain("cars, surfaces", wgpu::TextureFormat::Rgba8Unorm, [255; 4]),
        };
        let grid_map = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dents of cars"),
            size: wgpu::Extent3d {
                width: NODES[0] as u32,
                height: NODES[1] as u32,
                depth_or_array_layers: (GRIDS * NODES[2]) as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dents of cars"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sharp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("cars"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let [cars, parts] = [list::<CarData>(device, "cars", 8), list::<PartData>(device, "parts of cars", 256)];
        let group = group(device, &layout, [&cars, &parts], &grid_map, [&smooth, &sharp], &pictures);
        Self {
            scene: pipeline(
                "cars",
                &scene,
                "drive",
                Some(("shade_car", targets.light.into())),
                depth(true, Greater, Default::default()),
                targets.samples,
            ),
            shadow: pipeline("shadows of cars", &shadow, "drive_shadow", None, depth(true, Less, shadow_bias), 1),
            pane: pipeline(
                "windows of cars",
                &scene,
                "drive",
                Some(("shade_pane", glazed)),
                depth(false, Greater, Default::default()),
                1,
            ),
            // It only takes the place of the sea, and leaves the picture alone.
            lid: pipeline(
                "lids of boats",
                &scene,
                "drive",
                Some(("shade_lid", wgpu::ColorTargetState { write_mask: wgpu::ColorWrites::empty(), ..targets.light.into() })),
                depth(true, Greater, Default::default()),
                1,
            ),
            layout,
            models: Vec::new(),
            pictures,
            grid_map,
            grids: Default::default(),
            smooth,
            sharp,
            cars,
            parts,
            group,
            drawn: Vec::new(),
            movers: Vec::new(),
            stood: Vec::new(),
            burning: Vec::new(),
            flashing: Vec::new(),
            lamps: Vec::new(),
            frame: 0,
        }
    }

    /// Takes in all cars of the library in place of those that were there. The number
    /// of each is its place in the list that this returns.
    pub fn load(&mut self, gpu: &Gpu, path: &Path) -> Result<Vec<(Model, Size)>, String> {
        let mut garage = Garage::open(path)?;
        let cars = garage.cars()?;
        // Simpler versions of all of them are made while their pictures are on their way.
        let next = AtomicUsize::new(0);
        let some = || {
            let numbers = std::iter::from_fn(|| Some(next.fetch_add(1, Ordering::Relaxed)).filter(|&it| it < cars.len()));
            numbers.map(|it| (it, coarser(&cars[it].0))).collect::<Vec<_>>()
        };
        let (pictures, versions) = std::thread::scope(|scope| {
            let runs: Vec<_> = (0..HANDS).map(|_| scope.spawn(some)).collect();
            let pictures = Pictures::load(gpu, &mut garage);
            let versions = runs.into_iter().map(|it| it.join().map_err(|_| "a car can't be made simpler".to_owned()));
            (pictures, versions.collect::<Result<Vec<_>, _>>())
        });
        let mut versions = versions?.concat();
        versions.sort_by_key(|it| it.0);
        self.pictures = pictures?;
        self.regroup(gpu);
        self.models.clear();
        for ((model, _), (_, versions)) in cars.iter().zip(&versions) {
            self.hold(gpu, model, versions);
        }
        Ok(cars)
    }

    /// After one of the things that all cars share was replaced.
    fn regroup(&mut self, gpu: &Gpu) {
        let samplers = [&self.smooth, &self.sharp];
        self.group = group(&gpu.device, &self.layout, [&self.cars, &self.parts], &self.grid_map, samplers, &self.pictures);
    }

    /// Takes in a model, and returns the number that [`CarPose::model`] knows it by.
    pub fn add(&mut self, gpu: &Gpu, model: &Model) -> usize {
        self.hold(gpu, model, &coarser(model))
    }

    fn hold(&mut self, gpu: &Gpu, model: &Model, versions: &[Coarse]) -> usize {
        let buffer = |label, bytes: &[u8], usage| {
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: bytes, usage })
        };
        let made_of = |first: u32| {
            let corner = model.indices.get(first as usize).map(|&it| &model.corners[it as usize]);
            corner.map_or(stuff::PLAIN, |it| it.look[0])
        };
        // All versions lie in one list, one after the other.
        let mut indices = model.indices.clone();
        let mut firsts = [0; VERSIONS];
        for (first, version) in firsts.iter_mut().zip(versions) {
            *first = indices.len() as u32;
            indices.extend(&version.indices);
        }
        self.models.push(Held {
            corners: buffer("car", bytemuck::cast_slice(&with_bulbs(model)), wgpu::BufferUsages::VERTEX),
            indices: buffer("car", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            off: std::array::from_fn(|version| if version == 0 { 0.0 } else { versions[version - 1].off }),
            bulbs: bulbs_of(model),
            beacons: beacons_of(model),
            parts: model
                .parts
                .iter()
                .enumerate()
                .map(|(part, it)| HeldPart {
                    ranges: std::array::from_fn(|version| match version {
                        0 => it.first..it.first + it.count,
                        _ => {
                            let own = &versions[version - 1].parts[part];
                            firsts[version - 1] + own.start..firsts[version - 1] + own.end
                        }
                    }),
                    glass: matches!(made_of(it.first), stuff::GLASS | stuff::WHIRL),
                    lid: it.role == Role::Lid,
                    wheel: if let Role::Wheel(which) = it.role { Some(usize::from(which).min(3)) } else { None },
                    low: it.low,
                    high: it.high,
                })
                .collect(),
        });
        self.models.len() - 1
    }

    /// Replaces the cars that are drawn.
    pub fn set(&mut self, gpu: &Gpu, poses: &[CarPose]) {
        self.frame += 1;
        self.clear();
        let (mut cars, mut parts) = (Vec::new(), Vec::new());
        for pose in poses {
            let Some(model) = self.models.get(pose.model) else { continue };
            let first = parts.len() as u32;
            let mut own = (Vec3::MAX, Vec3::MIN);
            // The same with its doors shut.
            let mut shut = own;
            let (mut solid, mut panes, mut lids): (Vec<usize>, Vec<_>, Vec<usize>) = Default::default();
            let (mut feet, mut new) = ([None; 4], [None; 4]);
            // A wheel that lies in the street has no car above it.
            let whole = pose.parts.iter().zip(&model.parts).any(|(it, part)| it.is_some() && part.wheel.is_none());
            for (number, (it, part)) in pose.parts.iter().zip(&model.parts).enumerate() {
                if let Some(wheel) = part.wheel {
                    new[wheel] = Some(foot(&Mat4::IDENTITY, part));
                }
                let Some(it) = it else {
                    parts.push(PartData::default());
                    continue;
                };
                let [x, y, z] = [0, 1, 2].map(|row| it.moved.row(row));
                // A wheel says where its middle is and how large it is, if it turns below a car.
                let span = match part.wheel {
                    Some(_) if whole => it.moved.transform_point3(0.5 * (part.low + part.high)).extend(0.5 * (part.high.y - part.low.y)),
                    Some(_) => Vec4::ZERO,
                    None => Vec4::new(part.low.z, (part.high.z - part.low.z).max(0.01), 0.0, 0.0),
                };
                parts.push(PartData {
                    rows: [x, y, z],
                    state: Vec4::new(it.broken, it.fold, f32::from(part.wheel.is_none()), pose.clear),
                    span,
                });
                let (low, high) = around(&it.moved, part.low, part.high);
                own = (own.0.min(low), own.1.max(high));
                shut = (shut.0.min(part.low), shut.1.max(part.high));
                if let Some(wheel) = part.wheel {
                    feet[wheel] = Some(foot(&it.moved, part));
                }
                if part.lid {
                    lids.push(number);
                } else if part.glass {
                    panes.push((number, pose.now.transform_point3(0.5 * (low + high))));
                } else {
                    solid.push(number);
                }
            }
            if own.0.x > own.1.x {
                parts.truncate(first as usize);
                continue;
            }
            self.burning.push(model.bulbs.iter().filter_map(|it| shines(it, pose)).collect());
            // No two of them flash at the same moment.
            let later = (pose.key as f32 * 0.618).fract();
            let burns = |it: &&Beacon| pose.siren > 0.0 && pose.parts.get(it.part).is_some_and(|it| it.is_some_and(|it| it.broken < 0.9));
            self.flashing.extend(model.beacons.iter().filter(burns).map(|it| {
                let lamp = Lamp::new(pose.now.transform_point3(it.place), BLUE * pose.siren, 26.0);
                (Lamp { starts: Lamp::FLASHES, haze: 0.7, ..lamp }, later, it.turn)
            }));
            let [r, g, b] = pose.paint.map(|it| (f32::from(it) / 255.0).powf(2.2));
            // Only grey paint has flakes of metal in it.
            let spread = pose.paint.iter().max().unwrap_or(&0) - pose.paint.iter().min().unwrap_or(&0);
            let grey = spread < 14 && (60..215).contains(&pose.paint[1]);
            let grid = self.grid_of(gpu, pose);
            let level = pose.now.inverse().transform_vector3(Vec3::Y.cross(pose.now.z_axis.truncate()));
            let wheels = on_the_ground(feet, new, level.normalize_or(Vec3::X)).filter(|_| whole && pose.shades > 0.0);
            if let Some((feet, gone)) = wheels {
                self.stood.push(Stood::on_wheels(pose.now, feet, gone, shut, pose.shades));
            }
            // How high the road is below its wheels, in its own frame, and how firmly it stands on it.
            let (high, firm) = wheels.map_or((0.0, 0.0), |(feet, _)| (feet.iter().map(|it| it.y).sum::<f32>() / 4.0, pose.shades));
            let road = Vec4::new(high, firm, pose.burnt.x, pose.burnt.y);
            cars.push(CarData {
                place: pose.now,
                low: pose.dents.low,
                grid: grid.map_or(-1.0, |it| it as f32),
                nodes: pose.dents.step.recip(),
                parts: first,
                paint: Vec4::new(r, g, b, f32::from(grey)),
                lamps: pose.lamps.into(),
                road,
                siren: Vec4::new(pose.siren, later, 0.0, 0.0),
            });
            let (low, high) = around(&pose.now, own.0, own.1);
            let bent = grid.is_some();
            self.drawn.push(Drawn { model: pose.model, solid, panes, lids, bent, version: 0, shade: [0; 2], low, high });
            // A little higher than the road, which does not move along.
            let (low, high) = (own.0 - 0.06 + Vec3::Y * 0.08, own.1 + 0.06);
            self.movers.push(Mover { now: pose.now, before: pose.before, low, high });
        }
        if cars.is_empty() {
            return;
        }
        let device = &gpu.device;
        let short = |buffer: &wgpu::Buffer, bytes: &[u8]| buffer.size() < bytes.len() as u64;
        let (one, two): (&[u8], &[u8]) = (bytemuck::cast_slice(&cars), bytemuck::cast_slice(&parts));
        if short(&self.cars, one) || short(&self.parts, two) {
            self.cars = list::<CarData>(device, "cars", cars.len().next_power_of_two());
            self.parts = list::<PartData>(device, "parts of cars", parts.len().next_power_of_two());
            self.regroup(gpu);
        }
        gpu.queue.write_buffer(&self.cars, 0, one);
        gpu.queue.write_buffer(&self.parts, 0, two);
    }

    pub fn clear(&mut self) {
        self.drawn.clear();
        self.movers.clear();
        self.stood.clear();
        self.burning.clear();
        self.flashing.clear();
        self.lamps.clear();
    }

    /// Picks a version of every car for a camera to which a metre that is a metre away is
    /// so many pixels large, and lets their blue lights flash.
    pub fn follow(&mut self, eye: Vec3, pixels: f32, time: f32) {
        for it in &mut self.drawn {
            let away = (it.low - eye).max(eye - it.high).max(Vec3::ZERO).length().max(0.5);
            let off = &self.models[it.model].off;
            let fits = off.iter().rposition(|off| off * pixels / away < UNSEEN).unwrap_or(0);
            it.version = fits.saturating_sub(usize::from(it.bent));
            // From close by that has to be the same: a simpler one stands out here and there.
            it.shade = [it.version, it.version.max(1)];
        }
        self.lamps.clear();
        for own in &self.burning {
            let away = own.iter().map(|it| it.place.distance(eye)).fold(f32::MAX, f32::min);
            // Only whoever drives a car sees how far its lamps reach. The others share the road
            // with many, so theirs reach less far, and are as bright all the same. The single one
            // of a scooter reaches even less far: in town there are dozens of them on one road.
            let ahead = |it: &&Lamp| it.reach >= 50.0;
            let less = if own.iter().filter(ahead).count() == 1 { 0.55 } else { 0.3 } * share(8.0, 14.0, away);
            let kept = own.iter().map(|it| if ahead(&it) { shorter(it, less) } else { *it });
            // From further away nobody can tell the light of two lamps from that of one.
            if away < 14.0 {
                self.lamps.extend(kept);
                continue;
            }
            self.lamps.extend(own.iter().map(|it| Lamp { reach: 0.0, ..*it }));
            for pair in kept.collect::<Vec<_>>().chunk_by(|a, b| a.reach == b.reach) {
                let count = pair.len() as f32;
                let place = pair.iter().map(|it| it.place).sum::<Vec3>() / count;
                self.lamps.push(Lamp { place, colour: pair[0].colour * count, haze: 0.0, ..pair[0] });
            }
        }
        self.lamps.extend(self.flashing.iter().filter(|it| flash(time, it.1, it.2) > 0.0).map(|it| it.0));
    }

    /// Brings the grid of a bent car to the GPU, unless it is there already.
    fn grid_of(&mut self, gpu: &Gpu, pose: &CarPose) -> Option<usize> {
        let dents = &pose.dents;
        if dents.version == 0 || dents.nodes.len() != NODES.iter().product::<usize>() {
            return None;
        }
        let known = self.grids.iter().position(|it| it.key == pose.key && it.version > 0);
        // Or the one that nobody has looked at for the longest time.
        let slot = known.or_else(|| {
            let oldest = (0..GRIDS).min_by_key(|&it| self.grids[it].shown)?;
            (self.grids[oldest].shown < self.frame).then_some(oldest)
        })?;
        let old = std::mem::replace(
            &mut self.grids[slot],
            Grid { key: pose.key, version: dents.version, shown: self.frame },
        );
        if known.is_none() || old.version != dents.version {
            let texels: Vec<[u16; 4]> =
                dents.nodes.iter().map(|it| it.to_array().map(|it| f16::from_f32(it).to_bits())).collect();
            let [width, height, depth] = NODES.map(|it| it as u32);
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.grid_map,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: slot as u32 * depth },
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&texels),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(8 * width),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d { width, height, depth_or_array_layers: depth },
            );
        }
        Some(slot)
    }

    /// Draws everything but glass, with the other groups of the pass bound. It puts
    /// its own group in the place of the plants'. Returns whether it did.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume, map: Option<Map>) -> bool {
        /// Where a car is hardly wider than a texel, its shadow would jump along with it, in metres.
        const COARSEST: f32 = 1.0;
        !map.is_some_and(|it| it.texel > COARSEST)
            && self.draw_those(pass, map, |index| seen.touches(self.drawn[index].low, self.drawn[index].high))
    }

    /// Draws them into the map of a lamp, but for the car that carries this lamp: its own
    /// lamps shine on nothing of it, and their map may look from a little beside where they are.
    pub fn draw_lamp_shadow(&self, pass: &mut wgpu::RenderPass<'_>, shade: &Shade) -> bool {
        const AROUND: f32 = 0.25;
        self.draw_those(pass, Some(Map::of(0, &shade.cascade)), |index| {
            let (it, mover) = (&self.drawn[index], &self.movers[index]);
            let from = mover.now.inverse().transform_point3(shade.looks_from());
            let within = from.cmpge(mover.low - AROUND).all() && from.cmple(mover.high + AROUND).all();
            shade.volume().touches(it.low, it.high) && !within
        })
    }

    fn draw_those(&self, pass: &mut wgpu::RenderPass<'_>, map: Option<Map>, wanted: impl Fn(usize) -> bool) -> bool {
        if self.drawn.is_empty() {
            return false;
        }
        pass.set_bind_group(3, &self.group, &[]);
        pass.set_pipeline(if map.is_some() { &self.shadow } else { &self.scene });
        for (index, it) in self.drawn.iter().enumerate().filter(|(index, _)| wanted(*index)) {
            let model = &self.models[it.model];
            pass.set_vertex_buffer(0, model.corners.slice(..));
            pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint32);
            let instance = (index as u32) << 3 | map.map_or(0, |it| it.index);
            // Close by the car that is seen shades itself, further away a simpler one does.
            let version = map.map_or(it.version, |map| it.shade[usize::from(map.texel > 0.08)]);
            for range in joined(it.solid.iter().map(|&part| &model.parts[part].ranges[version])) {
                pass.draw_indexed(range, 0, instance..instance + 1);
            }
        }
        true
    }

    /// Closes every open boat, in the pass of the water and before that: see
    /// [`Role::Lid`]. Returns whether its group took the place of the water's.
    pub fn draw_lids(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume) -> bool {
        let mut any = false;
        let open = |it: &Drawn| !it.lids.is_empty() && seen.touches(it.low, it.high);
        for (index, it) in self.drawn.iter().enumerate().filter(|(_, it)| open(it)) {
            if !std::mem::replace(&mut any, true) {
                pass.set_pipeline(&self.lid);
                pass.set_bind_group(3, &self.group, &[]);
            }
            let (model, instance) = (&self.models[it.model], (index as u32) << 3);
            pass.set_vertex_buffer(0, model.corners.slice(..));
            pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint32);
            for &part in &it.lids {
                pass.draw_indexed(model.parts[part].ranges[0].clone(), 0, instance..instance + 1);
            }
        }
        any
    }

    /// Draws the glass over everything else, in the pass of the water.
    pub fn draw_panes(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume, eye: Vec3) {
        let mut panes: Vec<(f32, u32, &Held, Range<u32>)> = Vec::new();
        for (index, it) in self.drawn.iter().enumerate().filter(|(_, it)| seen.touches(it.low, it.high)) {
            let (model, instance) = (&self.models[it.model], (index as u32) << 3);
            let sheets = it.panes.iter().map(|(part, middle)| (middle.distance(eye), &model.parts[*part].ranges[it.version]));
            if it.version < 2 {
                panes.extend(sheets.map(|(away, range)| (away, instance, model, range.clone())));
            } else {
                // From afar nobody sees which sheet is in front of which.
                let away = (0.5 * (it.low + it.high)).distance(eye);
                panes.extend(joined(sheets.map(|it| it.1)).into_iter().map(|range| (away, instance, model, range)));
            }
        }
        if panes.is_empty() {
            return;
        }
        panes.sort_by(|a, b| b.0.total_cmp(&a.0));
        pass.set_pipeline(&self.pane);
        pass.set_bind_group(3, &self.group, &[]);
        for (_, instance, model, range) in panes {
            pass.set_vertex_buffer(0, model.corners.slice(..));
            pass.set_index_buffer(model.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(range, 0, instance..instance + 1);
        }
    }

    pub fn movers(&self) -> &[Mover] {
        &self.movers
    }

    /// Those that stand on their wheels.
    pub fn stood(&self) -> &[Stood] {
        &self.stood
    }
}

/// The lowest place of a wheel that was moved, and how thick it is.
fn foot(moved: &Mat4, wheel: &HeldPart) -> Vec4 {
    let size = wheel.high - wheel.low;
    (moved.transform_point3(0.5 * (wheel.low + wheel.high)) - Vec3::Y * 0.5 * size.y).extend(size.x)
}

/// Where the wheels of a car or a scooter are on the ground, front left first, and which of
/// them are gone. `feet` are those that it still has, and `new` where each was when it was
/// built. `level` points across it, along the ground.
fn on_the_ground(feet: [Option<Vec4>; 4], new: [Option<Vec4>; 4], level: Vec3) -> Option<([Vec4; 4], [bool; 4])> {
    match (feet, new) {
        // A scooter leans, but the ground does not lean with it: two wheels are on a level
        // line across it, close to each of its own.
        ([Some(front), None, Some(rear), None], [_, None, _, None]) => {
            let beside = (0.04 * level).extend(0.0);
            Some(([front + beside, front - beside, rear + beside, rear - beside], [false; 4]))
        }
        (_, [Some(a), Some(b), Some(c), Some(d)]) if feet.iter().flatten().count() >= 2 => {
            let gone = feet.map(|it| it.is_none());
            let new = [a, b, c, d];
            let mut all: [Vec4; 4] = std::array::from_fn(|wheel| feet[wheel].unwrap_or(new[wheel]));
            // Where one is gone, the ground is as high as the other three say.
            if let Some(lost) = gone.iter().position(|it| *it).filter(|_| feet.iter().flatten().count() == 3) {
                all[lost].y = all[lost ^ 1].y + all[lost ^ 2].y - all[lost ^ 3].y;
            }
            Some((all, gone))
        }
        _ => None,
    }
}

/// Those that follow each other in one go.
fn joined<'a>(ranges: impl Iterator<Item = &'a Range<u32>>) -> Vec<Range<u32>> {
    let mut all: Vec<Range<u32>> = Vec::new();
    for range in ranges.filter(|it| !it.is_empty()) {
        match all.last_mut().filter(|last| last.end == range.start) {
            Some(last) => last.end = range.end,
            None => all.push(range.clone()),
        }
    }
    all
}

/// A box around a box that is moved.
pub fn around(moved: &Mat4, low: Vec3, high: Vec3) -> (Vec3, Vec3) {
    let middle = moved.transform_point3(0.5 * (low + high));
    let half = 0.5 * (high - low);
    let [x, y, z] = [moved.x_axis, moved.y_axis, moved.z_axis].map(|it| it.truncate().abs());
    let half = x * half.x + y * half.y + z * half.z;
    (middle - half, middle + half)
}

fn list<T>(device: &wgpu::Device, label: &str, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (count * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub fn array_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use wgpu::{ShaderStages, TextureViewDimension::D2Array, TextureViewDimension::D3};
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let list = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only: true },
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("cars"),
        entries: &[
            entry(0, ShaderStages::VERTEX_FRAGMENT, list),
            entry(1, ShaderStages::VERTEX, list),
            entry(2, ShaderStages::VERTEX, texture(D3)),
            entry(3, ShaderStages::VERTEX, sampler),
            entry(4, ShaderStages::FRAGMENT, texture(D2Array)),
            entry(5, ShaderStages::FRAGMENT, texture(D2Array)),
            entry(6, ShaderStages::FRAGMENT, texture(D2Array)),
            entry(7, ShaderStages::FRAGMENT, sampler),
        ],
    })
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [cars, parts]: [&wgpu::Buffer; 2],
    grids: &wgpu::Texture,
    [smooth, sharp]: [&wgpu::Sampler; 2],
    pictures: &Pictures,
) -> wgpu::BindGroup {
    let grids = grids.create_view(&Default::default());
    let resources = [
        cars.as_entire_binding(),
        parts.as_entire_binding(),
        wgpu::BindingResource::TextureView(&grids),
        wgpu::BindingResource::Sampler(smooth),
        wgpu::BindingResource::TextureView(&pictures.colours),
        wgpu::BindingResource::TextureView(&pictures.normals),
        wgpu::BindingResource::TextureView(&pictures.surfaces),
        wgpu::BindingResource::Sampler(sharp),
    ];
    let entries: Vec<_> =
        (0..).zip(resources).map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("cars"), layout, entries: &entries })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_front_lamp_knows_its_middle() {
        let corner = |x: f32, y: f32, made: u8| Corner { position: [x, y, 2.0], look: [made, 0, 60, 0], ..Corner::default() };
        let pane = |x: f32, made: u8| [(0.0, 0.0), (0.2, 0.0), (0.2, 0.1), (0.0, 0.1)].map(|(right, up)| corner(x + right, up, made));
        let corners: Vec<Corner> = [pane(0.5, stuff::HEAD), pane(-0.7, stuff::HEAD), pane(0.0, stuff::PLAIN)].concat();
        let indices = (0..3).flat_map(|it| [0, 1, 2, 0, 2, 3].map(|corner| 4 * it + corner)).collect();
        let made = with_bulbs(&Model { corners, indices, ..Model::default() });
        assert!(made[..4].iter().all(|it| it.look[2..] == [188, 133]));
        assert!(made[4..8].iter().all(|it| it.look[2..] == [68, 133]));
        assert!(made[8..].iter().all(|it| it.look[2..] == [60, 0]));
    }
}
