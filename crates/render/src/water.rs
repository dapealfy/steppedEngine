//! waterEngine: the sea, lakes, rivers and waterfalls. They are drawn in a pass
//! of their own after everything solid, so that they see what lies below and
//! behind them. See water_engine.wgsl.

use std::f32::consts::{PI, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4, vec2, vec4};
use studio_core::structures::{Flow, Sheet};
use studio_core::{Gpu, Pool, Swell, harbour, surf};
use wgpu::util::DeviceExt;

use crate::caustics::Caustics;
use crate::fans::Fans;
use crate::frame::Volume;
use crate::ground::texture_entry;
use crate::land::LandMap;
use crate::marks;
use crate::nearest::{Closest, Nearest};
use crate::ripples::Ripples;
use crate::splash::Splashes;
use crate::waves::{Waves, swell};
use crate::{Camera, View, World};

/// Puffs of mist for each waterfall. Matches falls.wgsl.
const MIST: u32 = 72;
/// The grid of the sea and the lakes: rings around the camera, and cells along
/// each of them. They get wider with every metre. These match water.wgsl.
const RINGS: u32 = 480;
const SPOKES: u32 = 96;
const GROWTH: f32 = 0.02;
/// How many crests of the waves that one can surf get a strip of finer water, so many metres around the
/// camera, and the columns of each strip and of the lip to each side. These match strips.wgsl.
const STRIPS: usize = 4;
const CLOSE: f32 = 190.0;
const STRIP_COLUMNS: u32 = 200;
const LIP_COLUMNS: u32 = 64;
/// Lakes that can be told apart. A scene with more shows the first ones.
const LAKES: usize = 64;
/// Texels along each side of the picture of foam.
const FOAM: u32 = 512;
/// Further away than this many metres nobody sees the nets of light below the water.
/// Matches `caustics` in water_engine.wgsl.
const NETS: f32 = 80.0;

/// The waves of a beach don't come to the pier of the harbour: around this place on its plan, and as
/// many metres far.
const SHELTERED: (Vec2, f32) = (vec2(harbour::PIER, 0.5 * (harbour::EDGE + harbour::HEAD[1])), 60.0);

/// Matches `Water` in water_engine.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    heading: Vec2,
    spread: f32,
    sunken: f32,
    ripples: [Vec4; 2],
    surface: Vec4,
    levels: [Vec4; LAKES / 4],
    boxes: [Vec4; LAKES],
    lees: [Lee; surf::LEES.len()],
    beaches: [Beach; surf::SPOTS.len()],
    strips: [Vec4; STRIPS],
}

/// Matches `Lee` in breakers.wgsl, and the next one `Beach` there. A wave is one `Roller`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Lee {
    ends: [Vec2; 2],
    reach: f32,
    opens: f32,
    _pad: Vec2,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Beach {
    middle: Vec2,
    way: Vec2,
    wide: f32,
    gap: f32,
    breaks: f32,
    speed: f32,
    falls: f32,
    _pad: [f32; 3],
    rollers: [[f32; 8]; surf::MOST],
}

impl Beach {
    fn at(spot: &surf::Spot, time: f32) -> Self {
        Self {
            middle: spot.middle,
            way: spot.way(),
            wide: spot.half,
            gap: spot.gap(),
            breaks: spot.breaks,
            speed: spot.speed,
            falls: spot.falls(1.0),
            _pad: [0.0; 3],
            rollers: spot.rollers(time).map(|it| {
                [it.at, it.high, it.peak, it.lot(), it.broken[0], it.broken[1], it.peels[0], it.peels[1]]
            }),
        }
    }
}

/// The crests closest to a place that are high enough for a strip of their own. Matches `strips` in
/// water_engine.wgsl.
fn strips(eye: Vec2, time: f32) -> ([Vec4; STRIPS], u32) {
    let mut close = Vec::new();
    for (beach, spot) in surf::SPOTS.iter().enumerate() {
        let own = spot.own(eye);
        let wide = spot.half + surf::FADES;
        for (number, roller) in spot.rollers(time).iter().enumerate().filter(|it| (0.0..spot.breaks + 70.0).contains(&it.1.at)) {
            let right = own.x.clamp(-wide, wide);
            let away = own.distance(vec2(right, roller.at + surf::bows(right)));
            if away < CLOSE {
                close.push((away, vec4(beach as f32, number as f32, right, 0.0)));
            }
        }
    }
    close.sort_by(|a, b| a.0.total_cmp(&b.0));
    let all = std::array::from_fn(|index| close.get(index).map_or(Vec4::NEG_ONE, |it| it.1));
    (all, close.len().min(STRIPS) as u32)
}

/// Which lake covers each square of the ground.
struct Lakes {
    pools: Vec<Pool>,
    /// Squares along each side of the world.
    squares: u32,
    map: wgpu::TextureView,
    /// The corners of each lake in the north-west and south-east.
    boxes: Vec<(Vec2, Vec2)>,
}

/// Rivers, pools and waterfalls of the scene, as `Built` made them.
pub struct Flowing<'a> {
    pub water: Option<(&'a wgpu::Buffer, &'a wgpu::Buffer, u32)>,
    pub sheets: Option<(&'a wgpu::Buffer, &'a wgpu::Buffer, u32)>,
    /// How many waterfalls there are.
    pub falls: u32,
}

pub struct Water {
    /// Of every pipeline in the pass of the water.
    pub pipeline_layout: wgpu::PipelineLayout,
    layout: wgpu::BindGroupLayout,
    backdrop: wgpu::RenderPipeline,
    sea: wgpu::RenderPipeline,
    strip: wgpu::RenderPipeline,
    lip: wgpu::RenderPipeline,
    lake: wgpu::RenderPipeline,
    river: wgpu::RenderPipeline,
    sheet: wgpu::RenderPipeline,
    mist: wgpu::RenderPipeline,
    flying: wgpu::RenderPipeline,
    fan: wgpu::RenderPipeline,
    waves: Waves,
    /// The highest of them.
    swell: Swell,
    pub caustics: Caustics,
    /// Whether any water is close enough for its nets of light to be seen.
    pub nets: bool,
    pub nearest: Nearest,
    pub land: LandMap,
    foam: wgpu::TextureView,
    pub ripples: Ripples,
    pub splashes: Splashes,
    pub fans: Fans,
    sampler: wgpu::Sampler,
    /// For pictures that end at their borders.
    bounded: wgpu::Sampler,
    uniforms: wgpu::Buffer,
    grid: wgpu::Buffer,
    lakes: Lakes,
    /// How many rings of the grid it takes to reach the far side of each lake
    /// that is in sight, or nothing.
    shown: Vec<(u32, u32)>,
    /// How many crests have a strip of their own.
    strips: u32,
}

impl Water {
    /// The layouts are those of the frame, the maps of the terrain, and the light.
    pub fn new(
        gpu: &Gpu,
        [frame, terrain, light]: [&wgpu::BindGroupLayout; 3],
        target: wgpu::TextureFormat,
        depth: wgpu::TextureFormat,
    ) -> Self {
        let device = &gpu.device;
        let layout = layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[Some(frame), Some(terrain), Some(light), Some(&layout)],
            immediate_size: 0,
        });
        let source = wgsl!(
                "shaders/frame.wgsl",
                "shaders/marks.wgsl",
                "shaders/wind.wgsl",
                "shaders/atmosphere.wgsl",
                "shaders/clouds.wgsl",
                "shaders/light.wgsl",
                "shaders/noise.wgsl",
                "../../core/src/terrain/pieces.wgsl",
                "shaders/spray.wgsl",
                "shaders/water_engine.wgsl",
                "shaders/breakers.wgsl",
                "shaders/water.wgsl",
                "shaders/strips.wgsl",
                "shaders/rivers.wgsl",
                "shaders/falls.wgsl",
                "shaders/splash.wgsl",
                "shaders/fans.wgsl",
            );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("water"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        use wgpu::CompareFunction::{Always, Greater};
        // How each kind goes onto the picture: in its place, or as a veil over it.
        // A veil marks the pixel as watery, through a number set for the pass.
        let veil = wgpu::BlendState {
            color: wgpu::BlendState::ALPHA_BLENDING.color,
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let pipeline = |(vertex, fragment): (&str, &str),
                        buffers: &[wgpu::VertexBufferLayout<'_>],
                        topology,
                        blend: Option<wgpu::BlendState>,
                        compare| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &buffers.iter().cloned().map(Some).collect::<Vec<_>>(),
                },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth,
                    depth_write_enabled: Some(blend.is_none()),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::PrimitiveTopology::{TriangleList, TriangleStrip};
        let flows = wgpu::VertexBufferLayout {
            array_stride: size_of::<Flow>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32, 2 => Float32x2, 3 => Float32, 4 => Float32
            ],
        };
        let sheets = wgpu::VertexBufferLayout {
            array_stride: size_of::<Sheet>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32, 2 => Float32, 3 => Float32, 4 => Uint32, 5 => Float32
            ],
        };
        let sampler = |label, edge| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: edge,
                address_mode_v: edge,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            })
        };
        let waves = Waves::new(gpu);
        Self {
            backdrop: pipeline(("cover", "backdrop"), &[], TriangleList, None, Always),
            sea: pipeline(("still", "shade_sea"), &[], TriangleList, None, Greater),
            strip: pipeline(("strip", "shade_sea"), &[], TriangleList, None, Greater),
            lip: pipeline(("lip", "shade_lip"), &[], TriangleList, None, Greater),
            lake: pipeline(("still", "shade_lake"), &[], TriangleList, None, Greater),
            river: pipeline(("river", "shade_river"), &[flows], TriangleList, None, Greater),
            sheet: pipeline(("sheet", "shade_sheet"), &[sheets], TriangleList, Some(veil), Greater),
            mist: pipeline(("mist", "shade_mist"), &[], TriangleStrip, Some(veil), Greater),
            flying: pipeline(("flying", "shade_flying"), &[Splashes::LAYOUT], TriangleList, Some(veil), Greater),
            fan: pipeline(("fan", "shade_fan"), &Fans::LAYOUTS, TriangleList, Some(veil), Greater),
            caustics: Caustics::new(gpu, &waves.leaning),
            nets: false,
            waves,
            swell: swell(),
            nearest: Nearest::new(gpu),
            land: LandMap::new(gpu),
            foam: foam(gpu),
            ripples: Ripples::new(gpu),
            splashes: Splashes::new(gpu),
            fans: Fans::new(gpu),
            sampler: sampler("pictures of water", wgpu::AddressMode::Repeat),
            bounded: sampler("pictures of the screen", wgpu::AddressMode::ClampToEdge),
            uniforms: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("water"),
                size: size_of::<Uniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            grid: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("grid of water"),
                contents: bytemuck::cast_slice::<u16, u8>(&grid()),
                usage: wgpu::BufferUsages::INDEX,
            }),
            lakes: Lakes::new(gpu, &[], 1.0, 1),
            shown: Vec::new(),
            strips: 0,
            layout,
            pipeline_layout,
        }
    }

    /// Finds out what the next draw shows: the sea, and which lakes.
    pub fn upload(&mut self, gpu: &Gpu, world: &World<'_>, view: &View, aspect: f32, seen: &Volume) {
        let camera = &view.camera;
        let squares = world.heights.resolution() as u32 - 1;
        if self.lakes.pools != world.pools || (self.lakes.squares != squares && !world.pools.is_empty()) {
            self.lakes = Lakes::new(gpu, world.pools, world.heights.size(), squares);
        }
        let (heading, spread) = heading(camera, aspect);
        let (sunken, surface) = self.around(world, camera.eye, view.time).unwrap_or((0.0, 0.0));
        let shelter = harbour::world(SHELTERED.0);
        // From below nobody can tell, and there the rest of the sea would lie in front of them.
        let own = world.scene.sea.is_some() && sunken == 0.0;
        let (strips, count) = if own { strips(vec2(camera.eye.x, camera.eye.z), view.time) } else { ([Vec4::NEG_ONE; STRIPS], 0) };
        self.strips = count;
        let mut uniforms = Uniforms {
            heading,
            spread,
            sunken,
            ripples: self.ripples.windows(),
            surface: vec4(surface, shelter.x, shelter.y, SHELTERED.1),
            levels: Zeroable::zeroed(),
            boxes: Zeroable::zeroed(),
            lees: surf::LEES.map(|it| Lee { ends: it.ends, reach: it.reach, opens: it.opens, _pad: Vec2::ZERO }),
            beaches: surf::SPOTS.map(|it| Beach::at(&it, view.time)),
            strips,
        };
        self.shown.clear();
        let mut show = |lake: u32, level: f32, furthest: f32| {
            let finest = 0.12 * (0.5 * (camera.eye.y - level).abs()).clamp(1.0, 250.0);
            // It begins a little behind the camera, and waves need some room.
            let reach = furthest + 24.0 * finest + 10.0;
            let rings = ((reach * GROWTH / finest + 1.0).ln() / GROWTH).ceil() as u32;
            self.shown.push((lake, rings.clamp(1, RINGS)));
        };
        if let Some(sea) = world.scene.sea {
            // Match the curvature in still() in water.wgsl. The sea stays flat for
            // the first stretch, so the tangent lies at sqrt(flat² + 2Rh).
            let flat = vec2(camera.eye.x, camera.eye.z).length() + 0.75 * world.heights.size();
            let height = (camera.eye.y - sea).max(0.0);
            let horizon = (flat * flat + 2.0 * 6.36e6 * height).sqrt();
            show(0, sea, (1.02 * horizon).max(1e5));
        }
        for (index, (pool, &(low, high))) in world.pools.iter().zip(&self.lakes.boxes).enumerate() {
            uniforms.levels[index / 4][index % 4] = pool.surface;
            uniforms.boxes[index] = vec4(low.x, low.y, high.x, high.y);
            let corner = |at: Vec2, y| glam::vec3(at.x, pool.surface + y, at.y);
            if seen.touches(corner(low, -0.5), corner(high, 0.5)) {
                let eye = vec2(camera.eye.x, camera.eye.z);
                show(index as u32 + 1, pool.surface, (low - eye).abs().max((high - eye).abs()).length());
            }
        }
        gpu.queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));

        let eye = vec2(camera.eye.x, camera.eye.z);
        let below = |surface: f32| camera.eye.y - surface < NETS;
        let lakes = || self.lakes.pools.iter().zip(&self.lakes.boxes);
        self.nets = lakes().any(|(pool, &(low, high))| below(pool.surface) && eye.distance(eye.clamp(low, high)) < NETS)
            || around(eye, NETS, |at| {
                let sea = world.scene.sea.filter(|&sea| below(sea) && world.heights.height(at.x, at.y) < sea + 0.3);
                let river = || world.roads.river_at(at).filter(|it| it.1 > 0.0).map(|it| it.0);
                sea.is_some() || river().or_else(|| world.roads.pool_at(at)).is_some_and(below)
            });
    }

    /// The water that a place is in, as a number that matches `sunken` in
    /// water_engine.wgsl, and how high it stands there.
    fn around(&self, world: &World<'_>, place: Vec3, time: f32) -> Option<(f32, f32)> {
        let at = vec2(place.x, place.z);
        let ground = world.heights.height(at.x, at.y);
        // Not in a tunnel either.
        if place.y < ground - 1.0 {
            return None;
        }
        let sea = world.scene.sea.filter(|&sea| place.y < sea + 6.0 && ground < sea);
        let sea = sea.map(|sea| (1.0, sea + self.swell.height(at, sea - ground, time)));
        let lake = world.pools.iter().find(|pool| pool.covers(at)).map(|pool| (2.0, pool.surface));
        let river = world.roads.river_at(at).filter(|it| it.1 > 0.0).map(|(surface, _)| (3.0, surface));
        let pool = world.roads.pool_at(at).map(|surface| (3.0, surface));
        [sea, lake, river, pool].into_iter().flatten().find(|&(_, surface)| place.y < surface)
    }

    /// Moves the waves on to a time in seconds.
    pub fn stir(&mut self, gpu: &Gpu, pass: &mut wgpu::ComputePass<'_>, time: f32) {
        self.waves.update(gpu, pass, time);
    }

    /// What the pass of the water reads: the solid scene, its depth, and the
    /// closest things in it.
    pub fn group(&self, gpu: &Gpu, solid: &wgpu::TextureView, depth: &wgpu::TextureView, closest: &Closest) -> wgpu::BindGroup {
        use wgpu::BindingResource::{Sampler, TextureView};
        let [ripples, wakes] = self.ripples.maps();
        let resources = [
            self.uniforms.as_entire_binding(),
            TextureView(solid),
            TextureView(depth),
            TextureView(&closest.view),
            Sampler(&self.sampler),
            TextureView(&self.waves.moved),
            TextureView(&self.waves.leaning),
            TextureView(&self.foam),
            TextureView(ripples),
            TextureView(&self.land.view),
            TextureView(&self.lakes.map),
            TextureView(&self.caustics.view),
            TextureView(&closest.soft),
            Sampler(&self.bounded),
            TextureView(wakes),
        ];
        let entries: Vec<_> = resources
            .into_iter()
            .zip(0..)
            .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water"),
            layout: &self.layout,
            entries: &entries,
        })
    }

    /// Fills the picture with the solid scene. Expects every group to be bound, just
    /// like all that follows.
    pub fn fill(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.backdrop);
        pass.draw(0..3, 0..1);
    }

    /// Draws all water onto that.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, flowing: &Flowing<'_>, time: f32) {
        pass.set_blend_constant(marks::VEIL);
        pass.set_index_buffer(self.grid.slice(..), wgpu::IndexFormat::Uint16);
        // What is closest hides the rest of the sea, which then costs nothing there.
        if self.strips > 0 {
            pass.set_pipeline(&self.lip);
            pass.draw_indexed(0..LIP_COLUMNS * SPOKES * 6, 0, 0..2 * self.strips);
            pass.set_pipeline(&self.strip);
            pass.draw_indexed(0..STRIP_COLUMNS * SPOKES * 6, 0, 0..self.strips);
        }
        for &(lake, rings) in &self.shown {
            pass.set_pipeline(if lake == 0 { &self.sea } else { &self.lake });
            pass.draw_indexed(0..rings * SPOKES * 6, 0, lake..lake + 1);
        }
        let list = |pass: &mut wgpu::RenderPass<'_>, pipeline, (corners, indices, count): (&wgpu::Buffer, &wgpu::Buffer, u32)| {
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, corners.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..count, 0, 0..1);
        };
        if let Some(water) = flowing.water {
            list(pass, &self.river, water);
        }
        if let Some(sheets) = flowing.sheets {
            list(pass, &self.sheet, sheets);
        }
        if flowing.falls > 0 {
            pass.set_pipeline(&self.mist);
            pass.draw(0..4, 0..flowing.falls * MIST);
        }
        self.fans.draw(pass, &self.fan);
        self.splashes.draw(pass, &self.flying, time);
    }
}

impl Lakes {
    fn new(gpu: &Gpu, pools: &[Pool], size: f32, squares: u32) -> Self {
        let side = if pools.is_empty() { 1 } else { squares.max(1) };
        let mut covered = vec![0_u8; (side * side) as usize];
        if !pools.is_empty() {
            let square = |metres: f32| (((metres / size + 0.5) * side as f32).round().max(0.0) as usize).min(side as usize);
            for (pool, number) in pools.iter().take(LAKES).zip(1..) {
                for [low, high] in &pool.strips {
                    for row in square(low.y)..square(high.y) {
                        let start = row * side as usize;
                        covered[start + square(low.x)..start + square(high.x)].fill(number);
                    }
                }
            }
        }
        let texture = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("which lake"),
                size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            Default::default(),
            &covered,
        );
        Self {
            boxes: pools.iter().take(LAKES).map(corners).collect(),
            pools: pools.to_vec(),
            squares,
            map: texture.create_view(&Default::default()),
        }
    }
}

/// Whether something holds for any place within `reach` metres of another. Looks at one
/// every ten metres or so, and closest first.
fn around(place: Vec2, reach: f32, holds: impl Fn(Vec2) -> bool) -> bool {
    let rings = (reach / 10.0).ceil();
    (0..=rings as u32).map(|ring| ring as f32 / rings * reach).any(|away| {
        let count = 1 + (TAU * away / 10.0) as u32;
        (0..count).any(|index| holds(place + away * Vec2::from_angle(TAU * index as f32 / count as f32)))
    })
}

/// The corners of a lake in the north-west and south-east.
fn corners(pool: &Pool) -> (Vec2, Vec2) {
    pool.strips.iter().fold((Vec2::MAX, Vec2::MIN), |(low, high), strip| (low.min(strip[0]), high.max(strip[1])))
}

/// Which way the camera looks, seen from above, and half the angle that it takes
/// in. All around, if it sees what lies straight below or above it.
fn heading(camera: &Camera, aspect: f32) -> (Vec2, f32) {
    let flat = |it: glam::Vec3| vec2(it.x, it.z);
    let half_height = (camera.fov * 0.5).tan();
    let (forward, right, up) = (camera.forward(), camera.right(), camera.up());
    let ahead = flat(forward).normalize_or(Vec2::X);
    let climbs = forward.y.abs().max(1e-6);
    let inside = |side: f32, half: f32| (side / climbs).abs() < 1.1 * half;
    if inside(right.y, half_height * aspect) && inside(up.y, half_height) {
        return (ahead, PI);
    }
    let corners = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 1.0), vec2(1.0, 1.0)];
    let widest = corners.map(|it| ahead.angle_to(flat(camera.ray(it, aspect))).abs()).into_iter().fold(0.0, f32::max);
    (ahead, (widest + 0.08).min(PI))
}

/// Two triangles for each cell between two rings.
fn grid() -> Vec<u16> {
    let row = SPOKES + 1;
    let cell = |ring: u32, spoke: u32| {
        let a = ring * row + spoke;
        [a, a + 1, a + row, a + row, a + 1, a + row + 1].map(|it| it as u16)
    };
    (0..RINGS).flat_map(|ring| (0..SPOKES).flat_map(move |spoke| cell(ring, spoke))).collect()
}

/// Group 3 of the pass of the water. See water_engine.wgsl.
fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let only = wgpu::ShaderStages::FRAGMENT;
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let texture = |sample_type, view_dimension, multisampled| wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled,
    };
    use wgpu::TextureSampleType::{Depth, Float, Uint};
    use wgpu::TextureViewDimension::{D2, D2Array};
    let smooth = Float { filterable: true };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("water"),
        entries: &[
            entry(
                0,
                both,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            texture_entry(1, both, true),
            entry(2, only, texture(Depth, D2, true)),
            texture_entry(3, only, false),
            entry(4, both, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(5, both, texture(smooth, D2Array, false)),
            entry(6, only, texture(smooth, D2Array, false)),
            entry(7, both, texture(smooth, D2Array, false)),
            texture_entry(8, both, true),
            texture_entry(9, both, true),
            entry(10, only, texture(Uint, D2, false)),
            texture_entry(11, only, true),
            texture_entry(12, only, true),
            entry(13, only, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            texture_entry(14, both, true),
        ],
    })
}

/// Paints the pictures of foam and of falling water, with mip levels.
fn foam(gpu: &Gpu) -> wgpu::TextureView {
    let device = &gpu.device;
    let levels = FOAM.ilog2() + 1;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("foam"),
        size: wgpu::Extent3d { width: FOAM, height: FOAM, depth_or_array_layers: 2 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let level = |level| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: level,
            mip_level_count: Some(1),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    };
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("foam"),
        source: wgpu::ShaderSource::Wgsl(wgsl!("shaders/foam.wgsl").into()),
    });
    let pipeline = |entry| {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: None,
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        })
    };
    let (paint, halve) = (pipeline("paint"), pipeline("halve"));
    let mut encoder = device.create_command_encoder(&Default::default());
    for index in 0..levels {
        let made = level(index);
        let finer = level(index.saturating_sub(1));
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&made) }];
        if index > 0 {
            entries.push(wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&finer) });
        }
        let pipeline = if index == 0 { &paint } else { &halve };
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("foam"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        let groups = (FOAM >> index).div_ceil(8);
        pass.dispatch_workgroups(groups, groups, 1);
    }
    gpu.queue.submit([encoder.finish()]);
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::tests::answers;
    use glam::vec3;

    /// Whoever rides a wave, and whatever floats on it, has to be on the one that is drawn.
    #[test]
    fn the_waves_of_the_shaders_are_those_of_the_game() {
        let time = 4321.7;
        let list = |all: Vec<String>| all.join(", ");
        let beach = |spot: &surf::Spot| {
            let Beach { middle: m, way: w, wide, gap, breaks, speed, falls, rollers, .. } = Beach::at(spot, time);
            let one = |[at, high, peak, lot, a, b, c, d]: &[f32; 8]| {
                format!("Roller({at:?}, {high:?}, {peak:?}, {lot:?}, vec2f({a:?}, {b:?}), vec2f({c:?}, {d:?}))")
            };
            let rollers = list(rollers.iter().map(one).collect());
            format!(
                "Beach(vec2f({:?}, {:?}), vec2f({:?}, {:?}), {wide:?}, {gap:?}, {breaks:?}, {speed:?}, {falls:?}, 0.0, vec2f(0.0), array({rollers}))",
                m.x, m.y, w.x, w.y
            )
        };
        let lee = |it: &surf::Lee| {
            let [a, b] = it.ends;
            format!("Lee(vec4f({:?}, {:?}, {:?}, {:?}), {:?}, {:?}, vec2f(0.0))", a.x, a.y, b.x, b.y, it.reach, it.opens)
        };
        let source = wgsl!("shaders/noise.wgsl", "shaders/breakers.wgsl")
            + &format!(
                "struct Water {{ lees: array<Lee, 3>, beaches: array<Beach, 3> }}
                var<private> water: Water = Water(array({}), array({}));
                fn answer(it: vec4f) -> vec4f {{
                    let beach = beach_at(it.xy);
                    var up = 0.0;
                    if beach >= 0 {{ up = raised_by(beach, own_of(beach, it.xy), it.z, 0.0); }}
                    return vec4f(up, open_at(it.xy), f32(beach));
                }}",
                list(surf::LEES.iter().map(lee).collect()),
                list(surf::SPOTS.iter().map(beach).collect()),
            );
        // All over the beaches, from the sand to the deep water, and all over the sea.
        let near = (0..3000).map(|it| {
            let spot = &surf::SPOTS[it % 3];
            let own = vec2((it * 37 % 601) as f32 - 300.0, (it * 53 % 660) as f32 - 35.0);
            let at = spot.world(own);
            vec4(at.x, at.y, 0.04 * own.y + 0.3 * (it % 7) as f32, 0.0)
        });
        let far = (0..1000).map(|it| vec4((it * 71 % 8000) as f32 - 4000.0, (it * 29 % 8000) as f32 - 4000.0, 20.0, 0.0));
        let asked: Vec<Vec4> = near.chain(far).collect();
        let mut highest = 0.0_f32;
        for (ask, told) in asked.iter().zip(answers(&source, &Zeroable::zeroed(), &asked)) {
            let at = vec2(ask.x, ask.y);
            let (up, open) = (surf::height(at, ask.z, time), surf::open(at));
            assert!((told.x - up).abs() < 0.03, "{at}: {} m in the shader and {up} m in the game", told.x);
            assert!((told.y - open[0]).abs() < 0.01 && (told.z - open[1]).abs() < 0.01, "{at}: {told} instead of {open:?}");
            assert_eq!(told.w >= 0.0, surf::Spot::at(at).is_some(), "{at}");
            highest = highest.max(up);
        }
        assert!(highest > 2.0, "none of them is higher than {highest} m");
    }

    #[test]
    fn the_closest_crests_get_a_strip_of_their_own() {
        let spot = &surf::SPOTS[0];
        let time = 900.0;
        let (all, count) = strips(spot.world(vec2(20.0, 150.0)), time);
        assert!(count >= 2, "{count}");
        for it in &all[..count as usize] {
            assert!(it.x == 0.0 && (it.z - 20.0).abs() < 1e-3, "{it}");
        }
        assert!(all[count as usize..].iter().all(|it| it.x < 0.0));
        assert_eq!(strips(Vec2::ZERO, time).1, 0);
    }

    /// Whatever the camera can see of the water has to lie between the spokes.
    #[test]
    fn the_grid_covers_what_the_camera_sees() {
        let aspect = 1.6;
        for target in [vec3(1.0, -0.1, 0.3), vec3(-0.4, -0.9, 0.2), vec3(0.2, -3.0, -0.1), vec3(0.0, 0.6, 1.0)] {
            let camera = Camera::looking_at(glam::Vec3::ZERO, target);
            let (ahead, spread) = heading(&camera, aspect);
            assert!((ahead.length() - 1.0).abs() < 1e-5);
            for x in -10..=10 {
                for y in -10..=10 {
                    let ray = camera.ray(vec2(x as f32, y as f32) / 10.0, aspect);
                    let angle = ahead.angle_to(vec2(ray.x, ray.z)).abs();
                    assert!(angle <= spread + 1e-4, "{angle} is outside {spread} looking at {target}");
                }
            }
        }
    }
}
