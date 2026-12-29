//! Draws towns: buildings, poles and cables. What is close is built in fine
//! detail, square by square, while the camera moves; what is far away stays
//! coarse. See studio-town and town.wgsl.

use std::collections::{HashMap, VecDeque};
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4, vec4};
use studio_assets::town::{LAYERS, RELIEFS, TownIndex};
use studio_assets::{Format, Pack};
use studio_core::{Building, BuildingKind, Gpu, Lamp, Network, Origin, Scene, Town};
use studio_town::mesh::look;
use studio_town::{CableKind, Corner, Detail, Hung, Lot, Mesh, Placed, Plant, Settled, merak};
use wgpu::util::DeviceExt;

use crate::World;
use crate::frame::{CASCADES, Cascade, Volume};
use crate::lamps::Shade;
use crate::plants::{Targets, sunward};

/// Up to these distances the finer levels of detail are used, in metres.
const REACH: [f32; 3] = [70.0, 210.0, 760.0];
/// The finest detail that throws shadows into maps whose texels are up to so many metres wide:
/// what it leaves out hardly shows there. Anything coarser holds only roofs and walls.
const CASTING: [(f32, Detail); 3] = [(0.08, Detail::Near), (0.3, Detail::Middle), (2.0, Detail::Far)];
/// Goods on a stall, bars of a railing and whatever else is small throw their shadows only into
/// maps whose texels are narrower than this, in metres: right in front of the camera.
const LITTLE: f32 = 0.015;
/// Further away than this no cable is drawn. Matches town.wgsl.
const CABLES_END: f32 = 640.0;
/// Side of the squares that cables are drawn in, in metres.
const CABLE_SQUARE: f32 = 64.0;
/// Squares that were not drawn for so many frames are let go.
const FORGET: u64 = 240;
/// How many squares are handed to the GPU in one frame at most.
const UPLOADS: usize = 6;
/// Texels along each side of the map that tells where lots are.
const MAP: usize = 4096;

/// The pictures of walls, roofs and signs, and what each look uses.
pub struct Skins {
    pub colours: wgpu::TextureView,
    pub normals: wgpu::TextureView,
    pub table: wgpu::Buffer,
}

/// For each look, in the order of `look` in mesh.rs: the layer of its picture,
/// how many metres that covers, its roughness, and the strength of its relief.
pub const SKINS: [[f32; 4]; look::COUNT] = [
    [0.0, 2.0, 0.86, 0.7],   // plaster
    [1.0, 1.9, 0.92, 0.9],   // paras
    [2.0, 1.25, 0.9, 0.9],   // brick
    [14.0, 1.0, 0.92, 1.0],  // carved bands
    [15.0, 1.0, 0.92, 1.0],  // carved panel
    [3.0, 2.7, 0.88, 1.0],   // roof tiles
    [4.0, 2.3, 0.86, 1.0],   // fine roof tiles
    [5.0, 1.15, 1.0, 1.0],   // thatch
    [6.0, 1.5, 0.75, 0.8],   // wood
    [-1.0, 1.0, 0.6, 0.0],   // paint
    [7.0, 1.8, 0.6, 1.0],    // iron
    [8.0, 2.0, 0.55, 1.0],   // shutter
    [9.0, 1.8, 0.9, 1.0],    // rubble
    [10.0, 2.0, 0.8, 0.8],   // stone
    [11.0, 2.4, 0.5, 0.5],   // floor tiles
    [12.0, 1.7, 0.9, 1.0],   // bamboo
    [13.0, 1.8, 0.88, 0.8],  // pavers
    [-1.0, 1.0, 0.3, 0.0],   // joinery
    [-1.0, 1.0, 0.45, 0.0],  // sign
    [(LAYERS - 1) as f32, 1.0, 0.8, 0.0], // shelves
    [-1.0, 1.0, 0.9, 0.0],   // cloth
    [-1.0, 1.0, 0.05, 0.0],  // water
    [-1.0, 1.0, 0.95, 0.0],  // lawn
    [-1.0, 1.0, 0.95, 0.0],  // earth
    [-1.0, 1.0, 0.88, 0.0],  // concrete
    [-1.0, 1.0, 0.5, 0.0],   // lamp
    [-1.0, 1.0, 0.8, 0.0],   // leaf
    [-1.0, 1.0, 1.0, 0.0],   // inside
    [-1.0, 2.4, 0.62, 0.0],  // copper
    [-1.0, 1.0, 0.25, 0.0],  // lamp of a traffic light
    [-1.0, 1.0, 0.18, 0.0],  // tube of light
    [-1.0, 1.0, 0.16, 0.0],  // glazed tiles
    [0.0, 2.0, 0.92, 0.7],   // peeling plaster
    [16.0, 2.3, 0.93, 1.0],  // plaster with bricks showing
    [17.0, 2.7, 0.84, 0.6],  // washed paint
    [18.0, 2.0, 0.93, 1.0],  // coral stone
    [19.0, 2.0, 0.90, 1.0],  // worn bricks on a floor
    [20.0, 1.8, 0.95, 1.0],  // stones with moss
    [-1.0, 1.0, 0.45, 0.0],  // cladding
];

impl Skins {
    /// Plain colours, for when there are no pictures.
    fn plain(gpu: &Gpu) -> Self {
        let texture = |label, format, layers: usize, texel: [u8; 4]| {
            gpu.device.create_texture_with_data(
                &gpu.queue,
                &descriptor(label, format, layers, 1, 1),
                wgpu::util::TextureDataOrder::LayerMajor,
                &texel.repeat(layers),
            )
        };
        let colours = texture("town, colours", wgpu::TextureFormat::Rgba8UnormSrgb, LAYERS, [188, 188, 188, 128]);
        let normals = texture("town, normals", wgpu::TextureFormat::Rgba8Unorm, RELIEFS, [128; 4]);
        Self::new(gpu, &colours, &normals)
    }

    fn load(gpu: &Gpu, path: &Path) -> Result<Self, String> {
        let mut pack: Pack<TownIndex> = Pack::open(path)?;
        let TownIndex { side, levels, layers } = &pack.about;
        let (side, levels) = (*side, *levels);
        let fits = side.is_power_of_two() && side <= 4096 && levels == side.ilog2() + 1;
        if !fits || layers.len() != LAYERS {
            return Err(format!("{} was made by another version of the app", path.display()));
        }
        let texture = |label, format, layers| {
            gpu.device.create_texture(&descriptor(label, format, layers, side, levels))
        };
        let colours = texture("town, colours", wgpu::TextureFormat::Bc7RgbaUnormSrgb, LAYERS);
        let normals = texture("town, normals", wgpu::TextureFormat::Bc5RgUnorm, RELIEFS);
        for block in 0..LAYERS + RELIEFS {
            // The colours come first, and the reliefs after them.
            let (texture, format, layer) = match block.checked_sub(LAYERS) {
                None => (&colours, Format::Colour, block),
                Some(layer) => (&normals, Format::Pair, layer),
            };
            crate::surfaces::upload(gpu, texture, layer as u32, format, &pack.read(block)?)?;
            // Lets go of the copy, so that not all of them pile up in memory.
            gpu.queue.submit([]);
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| error.to_string())?;
        }
        Ok(Self::new(gpu, &colours, &normals))
    }

    fn new(gpu: &Gpu, colours: &wgpu::Texture, normals: &wgpu::Texture) -> Self {
        let view = |texture: &wgpu::Texture| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        Self {
            colours: view(colours),
            normals: view(normals),
            table: gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("looks of buildings"),
                contents: bytemuck::cast_slice(&SKINS),
                usage: wgpu::BufferUsages::UNIFORM,
            }),
        }
    }
}

fn descriptor(
    label: &'static str,
    format: wgpu::TextureFormat,
    layers: usize,
    side: u32,
    levels: u32,
) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: layers as u32,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }
}

/// A cable for the GPU. Matches `Cable` in town.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct CableData {
    from: [f32; 3],
    sag: f32,
    to: [f32; 3],
    radius: f32,
    bright: f32,
    luck: f32,
}

/// A square of the world at a level of detail.
type Key = (Detail, (i32, i32));

struct Held {
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// How many of its indices belong to things that throw shadows.
    casting: u32,
    count: u32,
    /// After them come those of glass that one looks through.
    panes: Range<u32>,
    /// Which of all these belong to leaves of doors.
    leaves: Vec<Hung>,
    low: Vec3,
    high: Vec3,
    /// What the library holds of it: see props.rs.
    props: Vec<Placed>,
    /// The last frame that drew it.
    used: u64,
}

impl Held {
    /// What to draw of some of its triangles while some leaves are drawn elsewhere: everything between them.
    fn without(&self, ajar: &[[u32; 2]], all: Range<u32>) -> impl Iterator<Item = Range<u32>> {
        let gone = self.leaves.iter().filter(|it| ajar.contains(&[it.lot, it.number]));
        let mut gone: Vec<Range<u32>> = gone.flat_map(|it| it.parts.clone()).filter(|it| !it.is_empty() && it.start >= all.start && it.end <= all.end).collect();
        gone.sort_unstable_by_key(|it| it.start);
        let mut from = all.start;
        let between = gone.into_iter().chain([all.end..all.end]).map(move |it| std::mem::replace(&mut from, it.end)..it.start);
        between.filter(|it| !it.is_empty())
    }
}

/// What a settled scene was worked out from.
#[derive(Clone)]
struct Cause {
    towns: Vec<Town>,
    buildings: Vec<Building>,
    network: Arc<Network>,
    /// The ground, however it was levelled since.
    ground: Origin,
}

impl Cause {
    fn is(&self, world: &World<'_>) -> bool {
        self.ground == *world.heights.origin()
            && Arc::ptr_eq(&self.network, world.roads)
            && self.towns == world.scene.towns
            && self.buildings == world.scene.buildings
    }
}

/// A settled scene with everything that was made for drawing it so far.
struct Stage {
    settled: Arc<Settled>,
    /// The roads that it was made for.
    roads: Arc<Network>,
    /// Tells its squares from those of others.
    number: u64,
    held: HashMap<Key, Held>,
    /// Squares that hold nothing worth drawing.
    empty: Vec<Key>,
    cables: Option<wgpu::Buffer>,
    /// Which cables lie in each square, with a box around them.
    spans: Vec<(Range<u32>, Vec3, Vec3)>,
}

pub struct Towns {
    scene: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    cable: wgpu::RenderPipeline,
    pub skins: Skins,
    /// Where lots are. It is replaced when a town changes.
    pub map: wgpu::Texture,
    shown: Stage,
    /// The next one, which takes over once everything in view is ready.
    coming: Option<Stage>,
    cause: Option<Cause>,
    settling: Option<(Cause, JoinHandle<Settled>)>,
    crew: Crew,
    /// The squares that this frame draws, and those that throw its shadows into
    /// each cascade.
    chosen: Vec<Key>,
    casting: [Vec<Key>; CASCADES],
    /// The leaves of doors that somebody else draws in this frame, by their lots and their numbers there.
    ajar: Vec<[u32; 2]>,
    frame: u64,
    stages: u64,
    size: f32,
}

impl Towns {
    pub fn new(gpu: &Gpu, targets: &Targets<'_>) -> Self {
        let device = &gpu.device;
        let source = wgsl!(
                "shaders/frame.wgsl",
                "shaders/marks.wgsl",
                "shaders/wind.wgsl",
                "shaders/hung.wgsl",
                "shaders/atmosphere.wgsl",
                "shaders/clouds.wgsl",
                "shaders/light.wgsl",
                "shaders/noise.wgsl",
                "shaders/surfaces.wgsl",
                "shaders/sward.wgsl",
                "shaders/rooms.wgsl",
                "shaders/town.wgsl",
            );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("town"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let corners = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint8x4
            ],
        })];
        let cables = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<CableData>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x2],
        })];
        let solid = |shaded: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("town"),
                layout: Some(if shaded { targets.scene } else { targets.shadow }),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(if shaded { "town" } else { "town_shadow" }),
                    compilation_options: Default::default(),
                    buffers: &corners,
                },
                // Thin things such as cloth have no back of their own.
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: targets.depth,
                    depth_write_enabled: Some(true),
                    // The camera's depth is reversed, a shadow map's is not.
                    depth_compare: Some(if shaded {
                        wgpu::CompareFunction::Greater
                    } else {
                        wgpu::CompareFunction::Less
                    }),
                    stencil: Default::default(),
                    bias: if shaded {
                        Default::default()
                    } else {
                        wgpu::DepthBiasState {
                            constant: 1,
                            slope_scale: 1.5,
                            clamp: 0.0,
                        }
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: if shaded { targets.samples } else { 1 },
                    ..Default::default()
                },
                fragment: shaded.then_some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("shade_town"),
                    compilation_options: Default::default(),
                    targets: &[Some(targets.light.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let glass = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("glass of shops"),
            layout: Some(targets.late),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("town"),
                compilation_options: Default::default(),
                buffers: &corners,
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: targets.depth,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("shade_pane"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: targets.light,
                    // It leaves the marks in the alpha of what lies behind it alone.
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING.color,
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let cable = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cables"),
            // Drawn after the water, which may lie behind them.
            layout: Some(targets.late),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("cable"),
                compilation_options: Default::default(),
                buffers: &cables,
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: targets.depth,
                // Later frames find a cable again by its depth (history.wgsl).
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("shade_cable"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: targets.light,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            scene: solid(true),
            shadow: solid(false),
            glass,
            cable,
            skins: Skins::plain(gpu),
            map: town_map(gpu, &Settled::default(), 1.0),
            shown: Stage::new(gpu, Arc::default(), Arc::default(), 0),
            coming: None,
            cause: None,
            settling: None,
            crew: Crew::new(2),
            chosen: Vec::new(),
            casting: Default::default(),
            ajar: Vec::new(),
            frame: 0,
            stages: 0,
            size: 0.0,
        }
    }

    /// Takes the pictures from the library.
    pub fn load(&mut self, gpu: &Gpu, library: &Path) -> Result<(), String> {
        self.skins = Skins::load(gpu, &library.join(studio_assets::town::FILE))?;
        Ok(())
    }

    /// What was built, as far as it is known.
    pub fn settled(&self) -> &Arc<Settled> {
        &self.shown.settled
    }

    /// Roads with the paths between the houses that are shown at them. While a town
    /// is being settled for other roads than before, those come without paths.
    pub fn with_paths<'a>(&'a self, roads: &'a Arc<Network>) -> &'a Arc<Network> {
        if Arc::ptr_eq(&self.shown.roads, roads) { &self.shown.settled.roads } else { roads }
    }

    fn only(&self, kind: BuildingKind) -> Option<&Lot> {
        self.shown.settled.lots.iter().find(|it| it.kind == kind)
    }

    /// Where the bank in the rice begins and ends that one can walk on, or zeros.
    pub fn bank(&self) -> Vec4 {
        self.only(BuildingKind::FieldBank).map_or(Vec4::ZERO, |lot| {
            let end = lot.at(0.0, lot.depth);
            vec4(lot.front.x, lot.front.y, end.x, end.y)
        })
    }

    /// The middle of the tail above the doors of Merak.
    pub fn tail(&self) -> Option<Vec3> {
        self.only(BuildingKind::Merak).map(merak::tail_of)
    }

    /// What that and its kitchen shed on what is around them. See `merak::lights`.
    pub fn lights_of_merak(&self, lit: f32, open: f32) -> Vec<Lamp> {
        let all = self.only(BuildingKind::Merak).map(|lot| merak::lights(lot, lit, open));
        all.into_iter().flatten().filter(|it| it.colour != Vec3::ZERO).collect()
    }

    /// Where the hinge of its kitchen door is on the plan.
    pub fn hinge(&self) -> Option<Vec2> {
        self.only(BuildingKind::Merak).map(merak::hinge_of)
    }

    /// The plants in all gardens.
    pub fn gardens(&self) -> impl Iterator<Item = &Plant> {
        self.shown.settled.facts.iter().flat_map(|it| &it.plants)
    }

    /// Everything in the squares of this frame that the library holds.
    pub fn props(&self) -> impl Iterator<Item = &Placed> {
        self.chosen.iter().filter_map(|it| self.shown.held.get(it)).flat_map(|it| &it.props)
    }

    /// The hedges and trees on boulevards.
    pub fn boulevards(&self) -> &[Plant] {
        &self.shown.settled.green
    }

    /// Follows the scene, and finds out which squares to draw. `zoom` says how
    /// much closer a long lens brings everything. With `wait` all of it is ready
    /// afterwards. Returns whether another town is shown than before.
    pub fn follow(&mut self, gpu: &Gpu, world: &World<'_>, eye: Vec3, zoom: f32, cascades: &[Cascade; CASCADES], wait: bool) -> bool {
        self.frame += 1;
        let mut changed = false;
        let current = self.cause.as_ref().is_some_and(|it| it.is(world));
        let under_way = self.settling.as_ref().is_some_and(|(cause, _)| cause.is(world));
        if !current && !under_way && (self.settling.is_none() || wait) {
            if let Some((_, job)) = self.settling.take() {
                // Out of date before it was done.
                drop(job);
            }
            let cause = Cause {
                towns: world.scene.towns.clone(),
                buildings: world.scene.buildings.clone(),
                network: world.roads.clone(),
                ground: world.heights.origin().clone(),
            };
            let (scene, network) = (without_paint(world.scene), world.roads.clone());
            let (heights, pools) = (world.heights.clone(), world.pools.to_vec());
            let job = std::thread::spawn(move || Settled::new(&scene, &network, &heights, &pools));
            self.settling = Some((cause, job));
        }
        if self.settling.as_ref().is_some_and(|(_, job)| wait || job.is_finished()) {
            let (cause, job) = self.settling.take().expect("it is there");
            let settled = job.join().expect("a town can be settled");
            let roads = cause.network.clone();
            self.cause = Some(cause);
            self.stages += 1;
            self.size = world.heights.size();
            self.coming = Some(Stage::new(gpu, settled.into(), roads, self.stages));
        }

        self.take_in(gpu, if wait { usize::MAX } else { UPLOADS });
        if let Some(mut coming) = self.coming.take() {
            let ready = self.prepare(gpu, &mut coming, eye, zoom, wait);
            if ready || self.shown.settled.is_empty() {
                self.map = town_map(gpu, &coming.settled, self.size);
                self.shown = coming;
                changed = true;
            } else {
                self.coming = Some(coming);
            }
        }
        let mut shown = std::mem::replace(&mut self.shown, Stage::nothing());
        self.prepare(gpu, &mut shown, eye, zoom, wait);
        let choice = shown.choose(eye, zoom);
        self.casting = cascades.each_ref().map(|cascade| {
            let least = CASTING.iter().find(|it| cascade.texel <= it.0).map_or(Detail::Distant, |it| it.1);
            shown.coarser(&choice.draw, least)
        });
        for key in choice.draw.iter().chain(self.casting.iter().flatten()) {
            if let Some(held) = shown.held.get_mut(key) {
                held.used = self.frame;
            }
        }
        // What is coarse is small, and is needed again soon.
        let frame = self.frame;
        shown.held.retain(|(detail, _), held| *detail >= Detail::Far || frame - held.used < FORGET);
        self.chosen = choice.draw;
        self.shown = shown;
        changed
    }

    /// From now on these leaves of doors are left out of their buildings.
    pub fn leave_out(&mut self, leaves: &[Hung]) {
        self.ajar = leaves.iter().map(|it| [it.lot, it.number]).collect();
    }

    /// Whether squares are still being built.
    pub fn is_busy(&self) -> bool {
        self.settling.is_some() || self.coming.is_some() || self.crew.is_busy()
    }

    /// Asks for the squares that a stage still needs. Returns whether it has all of them.
    fn prepare(&mut self, gpu: &Gpu, stage: &mut Stage, eye: Vec3, zoom: f32, wait: bool) -> bool {
        loop {
            let choice = stage.choose(eye, zoom);
            if choice.missing.is_empty() {
                return true;
            }
            if !wait {
                self.crew.ask(stage, choice.missing);
                return false;
            }
            // Everything at once, on all cores.
            let settled = &stage.settled;
            let jobs = Mutex::new(choice.missing.iter());
            let workers = std::thread::available_parallelism().map_or(4, |it| it.get()).min(8);
            let made: Vec<(Key, Mesh)> = std::thread::scope(|scope| {
                let hands: Vec<_> = (0..workers)
                    .map(|_| {
                        scope.spawn(|| {
                            let mut made = Vec::new();
                            loop {
                                let next = jobs.lock().expect("no other thread panics").next();
                                let Some(&(_, key)) = next else { return made };
                                made.push((key, settled.mesh(key.0, key.1)));
                            }
                        })
                    })
                    .collect();
                hands
                    .into_iter()
                    .flat_map(|hand| hand.join().expect("buildings can be built"))
                    .collect()
            });
            for (key, mesh) in made {
                stage.take(gpu, key, &mesh, self.frame);
            }
        }
    }

    /// Hands finished squares to the GPU.
    fn take_in(&mut self, gpu: &Gpu, most: usize) {
        for (number, key, mesh) in self.crew.finished(most) {
            let stages = [Some(&mut self.shown), self.coming.as_mut()];
            for stage in stages.into_iter().flatten().filter(|it| it.number == number) {
                stage.take(gpu, key, &mesh, self.frame);
            }
        }
    }

    fn draw_squares(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        squares: &[Key],
        seen: &dyn Fn(Vec3, Vec3) -> bool,
        cascade: Option<u32>,
        little: bool,
    ) {
        for key in squares {
            let Some(held) = self.shown.held.get(key) else { continue };
            if !seen(held.low, held.high) {
                continue;
            }
            let count = if little { held.count } else { held.casting };
            if count == 0 {
                continue;
            }
            pass.set_vertex_buffer(0, held.corners.slice(..));
            pass.set_index_buffer(held.indices.slice(..), wgpu::IndexFormat::Uint32);
            let instance = cascade.unwrap_or(0);
            for part in held.without(&self.ajar, 0..count) {
                pass.draw_indexed(part, 0, instance..instance + 1);
            }
        }
    }

    /// What draws buildings into the scene, or into the maps of shadows, for
    /// others that look like them.
    pub fn pipeline(&self, shaded: bool) -> &wgpu::RenderPipeline {
        if shaded { &self.scene } else { &self.shadow }
    }

    /// The same for their glass.
    pub fn glazing(&self) -> &wgpu::RenderPipeline {
        &self.glass
    }

    /// Expects every group of the scene pass to be bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume) {
        if self.chosen.is_empty() {
            return;
        }
        pass.set_pipeline(&self.scene);
        self.draw_squares(pass, &self.chosen, &|low, high| seen.touches(low, high), None, true);
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, cascade: &Cascade, index: u32) {
        if self.chosen.is_empty() {
            return;
        }
        pass.set_pipeline(&self.shadow);
        let volume = Volume::new(cascade.matrix);
        // What stands further towards the sun throws its shadow somewhere else.
        let side = sunward(cascade);
        let seen = |low: Vec3, high: Vec3| {
            let furthest = Vec3::select(side.truncate().cmpgt(Vec3::ZERO), high, low);
            side.dot(furthest.extend(1.0)) >= 0.0 && volume.touches(low, high)
        };
        let squares = &self.casting[index as usize];
        self.draw_squares(pass, squares, &seen, Some(index), cascade.texel < LITTLE);
    }

    /// Draws what stands in the light of a lamp into the map of its shadows, as finely as the
    /// camera sees it.
    pub fn draw_lamp_shadow(&self, pass: &mut wgpu::RenderPass<'_>, shade: &Shade) {
        if self.chosen.is_empty() {
            return;
        }
        pass.set_pipeline(&self.shadow);
        self.draw_squares(pass, &self.chosen, &|low, high| shade.touches(low, high), Some(0), false);
    }

    /// Draws what keeps the rain off into a map of what one sees from straight above.
    pub fn draw_roofs(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume) {
        if self.chosen.is_empty() {
            return;
        }
        pass.set_pipeline(&self.shadow);
        self.draw_squares(pass, &self.chosen, &|low, high| seen.touches(low, high), Some(0), false);
    }

    /// Glass that one looks through comes after what is solid behind it.
    pub fn draw_panes(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume) {
        let shown = self.chosen.iter().filter_map(|key| self.shown.held.get(key));
        let shown = shown.filter(|it| !it.panes.is_empty() && seen.touches(it.low, it.high));
        for (index, held) in shown.enumerate() {
            if index == 0 {
                pass.set_pipeline(&self.glass);
            }
            pass.set_vertex_buffer(0, held.corners.slice(..));
            pass.set_index_buffer(held.indices.slice(..), wgpu::IndexFormat::Uint32);
            for part in held.without(&self.ajar, held.panes.clone()) {
                pass.draw_indexed(part, 0, 0..1);
            }
        }
    }

    /// Cables are see-through at their edges, so they come after everything
    /// else, the sky included.
    pub fn draw_cables(&self, pass: &mut wgpu::RenderPass<'_>, eye: Vec3, zoom: f32, seen: &Volume) {
        let Some(cables) = &self.shown.cables else { return };
        pass.set_pipeline(&self.cable);
        pass.set_vertex_buffer(0, cables.slice(..));
        for (range, low, high) in &self.shown.spans {
            let away = eye.distance(eye.clamp(*low, *high)) / zoom;
            if away > CABLES_END || !seen.touches(*low, *high) {
                continue;
            }
            let corners = if away < 110.0 { 0..30 } else { 64..76 };
            pass.draw(corners, range.clone());
        }
    }
}

/// What to draw from a place, and what is missing for that, with distances.
struct Choice {
    draw: Vec<Key>,
    missing: Vec<(f32, Key)>,
}

impl Stage {
    fn nothing() -> Self {
        Self {
            settled: Arc::default(),
            roads: Arc::default(),
            number: u64::MAX,
            held: HashMap::new(),
            empty: Vec::new(),
            cables: None,
            spans: Vec::new(),
        }
    }

    fn new(gpu: &Gpu, settled: Arc<Settled>, roads: Arc<Network>, number: u64) -> Self {
        // Cables sorted by the square that their middle lies in.
        let mut order: Vec<((i32, i32), usize)> = settled
            .cables
            .iter()
            .enumerate()
            .map(|(index, cable)| {
                let middle = cable.at(0.5) / CABLE_SQUARE;
                ((middle.x.floor() as i32, middle.z.floor() as i32), index)
            })
            .collect();
        order.sort_unstable();
        let mut data = Vec::with_capacity(order.len());
        let mut spans: Vec<(Range<u32>, Vec3, Vec3)> = Vec::new();
        let mut last = None;
        for (square, index) in order {
            let cable = &settled.cables[index];
            let at = data.len() as u32;
            let low = cable.from.min(cable.to) - Vec3::new(0.5, cable.sag + 0.5, 0.5);
            let high = cable.from.max(cable.to) + 0.5;
            if last == Some(square) {
                let (range, all_low, all_high) = spans.last_mut().expect("it was begun");
                range.end = at + 1;
                (*all_low, *all_high) = (all_low.min(low), all_high.max(high));
            } else {
                spans.push((at..at + 1, low, high));
                last = Some(square);
            }
            data.push(CableData {
                from: cable.from.to_array(),
                sag: cable.sag,
                to: cable.to.to_array(),
                radius: cable.radius,
                bright: match cable.kind {
                    CableKind::Wire => 0.22,
                    CableKind::Rubber => 0.022,
                },
                luck: (index as f32 * 0.618_034).fract(),
            });
        }
        Self {
            cables: (!data.is_empty()).then(|| {
                gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("cables"),
                    contents: bytemuck::cast_slice(&data),
                    usage: wgpu::BufferUsages::VERTEX,
                })
            }),
            spans,
            settled,
            roads,
            number,
            held: HashMap::new(),
            empty: Vec::new(),
        }
    }

    fn take(&mut self, gpu: &Gpu, key: Key, mesh: &Mesh, frame: u64) {
        if mesh.is_empty() && mesh.props.is_empty() {
            self.empty.push(key);
            return;
        }
        let (low, high) = mesh.bounds();
        let indices: Vec<u32> = mesh.indices.iter().chain(&mesh.small).chain(&mesh.panes).copied().collect();
        let (casting, count) = (mesh.indices.len() as u32, (mesh.indices.len() + mesh.small.len()) as u32);
        let mut leaves = mesh.leaves.clone();
        for (part, from) in leaves.iter_mut().flat_map(|it| it.parts.iter_mut().zip([0, casting, count])) {
            *part = part.start + from..part.end + from;
        }
        let buffer = |label, contents: &[u8], usage| {
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        self.held.insert(
            key,
            Held {
                corners: buffer("corners of a town", bytemuck::cast_slice(&mesh.corners), wgpu::BufferUsages::VERTEX),
                indices: buffer("triangles of a town", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
                casting,
                count,
                panes: count..indices.len() as u32,
                leaves,
                low,
                high,
                props: mesh.props.clone(),
                used: frame,
            },
        );
    }

    fn has(&self, key: &Key) -> bool {
        self.held.contains_key(key) || self.empty.contains(key)
    }

    /// Every part of the world as finely as its distance asks for. Until a finer
    /// square is there, the coarser one around it stands in.
    fn choose(&self, eye: Vec3, zoom: f32) -> Choice {
        let mut choice = Choice {
            draw: Vec::new(),
            missing: Vec::new(),
        };
        for &square in self.settled.squares(Detail::Distant).keys() {
            self.visit((Detail::Distant, square), eye, zoom, &mut choice);
        }
        choice
    }

    /// The same squares, but none of them finer than `least`: larger ones stand in
    /// for the small ones they hold.
    fn coarser(&self, squares: &[Key], least: Detail) -> Vec<Key> {
        let mut result: Vec<Key> = squares
            .iter()
            .map(|&key| {
                let (mut detail, (mut x, mut z)) = key;
                while detail < least {
                    detail = Detail::ALL[detail as usize + 1];
                    (x, z) = (x.div_euclid(2), z.div_euclid(2));
                }
                let larger = (detail, (x, z));
                if self.has(&larger) { larger } else { key }
            })
            .collect();
        result.sort_unstable();
        result.dedup();
        result
    }

    fn visit(&self, key: Key, eye: Vec3, zoom: f32, choice: &mut Choice) {
        let (detail, (x, z)) = key;
        let Some(square) = self.settled.squares(detail).get(&(x, z)) else { return };
        let distance = eye.distance(eye.clamp(square.low, square.high));
        let level = detail as usize;
        let mut finer = Vec::new();
        if level > 0 {
            let detail = Detail::ALL[level - 1];
            finer = [(0, 0), (1, 0), (0, 1), (1, 1)]
                .map(|(dx, dz)| (detail, (2 * x + dx, 2 * z + dz)))
                .into_iter()
                .filter(|key| self.settled.squares(detail).contains_key(&key.1))
                .collect();
        }
        let ready = !finer.is_empty() && finer.iter().all(|key| self.has(key));
        if level > 0 && distance < REACH[level - 1] * zoom {
            if ready {
                for key in finer {
                    self.visit(key, eye, zoom, choice);
                }
                return;
            }
            let missing = finer.iter().filter(|key| !self.has(key));
            choice.missing.extend(missing.map(|&key| (distance, key)));
        }
        if self.has(&key) {
            choice.draw.push(key);
        } else {
            choice.missing.push((distance, key));
            if ready {
                // The camera has moved away faster than the coarse one was made.
                choice.draw.extend(finer);
            }
        }
    }
}

/// Threads that build squares beside the drawing.
struct Crew {
    shared: Arc<(Mutex<Work>, Condvar)>,
}

#[derive(Default)]
struct Work {
    jobs: VecDeque<(u64, Arc<Settled>, Key)>,
    /// What is being built right now.
    held: Vec<(u64, Key)>,
    done: VecDeque<(u64, Key, Mesh)>,
    over: bool,
}

impl Crew {
    fn new(hands: usize) -> Self {
        let shared: Arc<(Mutex<Work>, Condvar)> = Arc::default();
        for _ in 0..hands {
            let shared = shared.clone();
            std::thread::spawn(move || {
                let (work, bell) = &*shared;
                loop {
                    let mut now = work.lock().expect("no other thread panics");
                    let (number, settled, key) = loop {
                        if now.over {
                            return;
                        }
                        if let Some(job) = now.jobs.pop_front() {
                            break job;
                        }
                        now = bell.wait(now).expect("no other thread panics");
                    };
                    now.held.push((number, key));
                    drop(now);
                    let mesh = settled.mesh(key.0, key.1);
                    let mut now = work.lock().expect("no other thread panics");
                    now.held.retain(|it| *it != (number, key));
                    now.done.push_back((number, key, mesh));
                }
            });
        }
        Self { shared }
    }

    /// Replaces what a stage has asked for before. The nearest comes first.
    fn ask(&self, stage: &Stage, mut wanted: Vec<(f32, Key)>) {
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (work, bell) = &*self.shared;
        let mut now = work.lock().expect("no other thread panics");
        now.jobs.retain(|it| it.0 != stage.number);
        for (_, key) in wanted {
            let known = |it: &(u64, Key)| *it == (stage.number, key);
            let done = now.done.iter().any(|it| (it.0, it.1) == (stage.number, key));
            if !done && !now.held.iter().any(known) {
                now.jobs.push_back((stage.number, stage.settled.clone(), key));
            }
        }
        bell.notify_all();
    }

    fn finished(&self, most: usize) -> Vec<(u64, Key, Mesh)> {
        let mut now = self.shared.0.lock().expect("no other thread panics");
        let count = now.done.len().min(most);
        now.done.drain(..count).collect()
    }

    fn is_busy(&self) -> bool {
        let now = self.shared.0.lock().expect("no other thread panics");
        !now.jobs.is_empty() || !now.held.is_empty() || !now.done.is_empty()
    }
}

impl Drop for Crew {
    fn drop(&mut self) {
        if let Ok(mut now) = self.shared.0.lock() {
            now.over = true;
            now.jobs.clear();
        }
        self.shared.1.notify_all();
    }
}

/// A scene with only what a town depends on. Painted maps would keep memory alive.
fn without_paint(scene: &Scene) -> Scene {
    let mut bare = Scene::new(scene.size);
    bare.sea = scene.sea;
    bare.towns.clone_from(&scene.towns);
    bare.buildings.clone_from(&scene.buildings);
    bare.roads.clone_from(&scene.roads);
    bare
}

/// How far every place is from the nearest lot, and how much of a city it is
/// there. Without any lots it is a single texel that is far from all of them.
fn town_map(gpu: &Gpu, settled: &Settled, size: f32) -> wgpu::Texture {
    let side = if settled.lots.is_empty() { 1 } else { ((size / 2.0) as usize).clamp(256, MAP) };
    let texels = settled.map(size, side);
    gpu.device.create_texture_with_data(
        &gpu.queue,
        &wgpu::TextureDescriptor {
            label: Some("where lots are"),
            size: wgpu::Extent3d {
                width: side as u32,
                height: side as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        Default::default(),
        bytemuck::cast_slice(&texels),
    )
}

#[cfg(test)]
mod tests {
    use studio_core::signals::{PAUSE, YELLOW};

    /// Whoever drives asks the clock what a light shows, and the shader draws it.
    #[test]
    fn lights_change_when_the_clock_says_so() {
        let shader = include_str!("shaders/town.wgsl");
        for (name, seconds) in [("YELLOW", YELLOW), ("PAUSE", PAUSE)] {
            let line = format!("const SIGNAL_{name} = {seconds}.0;");
            assert!(shader.contains(&line), "{line}");
        }
    }
}
