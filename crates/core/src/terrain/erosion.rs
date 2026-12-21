//! Erosion, worked out on a coarser grid than the terrain and from coarse to
//! fine. It takes long enough to be spread over many frames, so it is done in
//! chunks, and kept for as long as nothing below it changes. See erosion.wgsl.

use bytemuck::{Pod, Zeroable};

use super::passes::{Pass, layout_storage, layout_texture, layout_uniform, slot};
use super::steps::Step;
use super::{STRIDE, map};
use crate::Gpu;

/// Samples of the terrain for each sample of the grid that erosion is worked
/// out on: two metres become eight in a world of eight kilometres.
pub const FACTOR: u32 = 4;
/// The coarsest level has no fewer samples a side than this.
const COARSEST: u32 = 65;
/// One chunk takes at most so many steps of single samples, some 8 ms on an
/// M2, and at most so many steps however small the level.
const CHUNK: u64 = 4 * 1025 * 1025;
const MOST_STEPS: u32 = 48;
/// How far all levels together carve, at the largest amount.
const CARVING: f32 = 0.3;
/// How much settles at the largest deposition.
const SETTLING: f32 = 1.0;
/// How strongly water keeps to the steepest way down.
const SPREAD: f32 = 4.0;
/// Mip levels of the maps.
const MAP_LEVELS: u32 = 5;
pub const MAP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Matches `Settings` in erosion.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Settings {
    side: u32,
    factor: u32,
    spacing: f32,
    sea: f32,
    erode: f32,
    settle: f32,
    talus: f32,
    crumble: f32,
    spread: f32,
    rain: f32,
    _pad: [f32; 2],
}

/// What an erosion step depends on: the steps below it, and its own settings
/// apart from how strongly and where it applies.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    below: Vec<Step>,
    settings: [f32; 4],
    sea: f32,
}

impl Key {
    fn of(steps: &[Step], index: usize) -> Self {
        let step = &steps[index];
        Self {
            below: steps[..index].to_vec(),
            settings: step.parameters.a,
            sea: step.parameters.b[0],
        }
    }

    fn matches(&self, steps: &[Step], index: usize) -> bool {
        let step = &steps[index];
        self.below[..] == steps[..index]
            && self.settings == step.parameters.a
            && self.sea == step.parameters.b[0]
    }
}

/// A finished erosion.
pub struct Eroded {
    key: Key,
    /// What erosion changed, and how much ground drains through each sample.
    pub result: wgpu::Texture,
    /// The ground before erosion.
    before: wgpu::Texture,
    /// How much of the change applies at each sample, as a full build last
    /// found it.
    pub applied: wgpu::Texture,
}

struct Level {
    side: u32,
    /// Steps to take on it.
    steps: u32,
    start: wgpu::Texture,
    heights: [wgpu::Texture; 2],
    water: [wgpu::Texture; 2],
    routes: wgpu::Texture,
}

/// An erosion under way.
struct Job {
    key: Key,
    settings: wgpu::Buffer,
    /// From the finest to the coarsest.
    levels: Vec<Level>,
    shrunk: bool,
    /// The level under way, counted from the coarsest.
    level: usize,
    /// Steps taken on it, once it has begun.
    taken: Option<u32>,
    /// Which water texture of the level holds the newest water.
    newest: usize,
    /// Work done and to do, in steps of single samples.
    done: u64,
    total: u64,
}

pub struct Erosion {
    size: f32,
    /// Samples a side of the finest level.
    side: u32,
    layout: wgpu::BindGroupLayout,
    route_layout: wgpu::BindGroupLayout,
    flow_layout: wgpu::BindGroupLayout,
    gather_layout: wgpu::BindGroupLayout,
    halve_layout: wgpu::BindGroupLayout,
    shrink: wgpu::ComputePipeline,
    fresh: wgpu::ComputePipeline,
    begin: wgpu::ComputePipeline,
    route: wgpu::ComputePipeline,
    flow: wgpu::ComputePipeline,
    crumble: wgpu::ComputePipeline,
    difference: wgpu::ComputePipeline,
    finish: wgpu::ComputePipeline,
    gather: wgpu::ComputePipeline,
    halve: wgpu::ComputePipeline,
    grid: wgpu::Buffer,
    done: Vec<Eroded>,
    job: Option<Job>,
    /// Flow, wear and sediment, with mip levels.
    maps: wgpu::Texture,
    /// Whether the maps hold nothing but zeros.
    blank: bool,
}

impl Erosion {
    pub fn new(gpu: &Gpu, size: f32, resolution: u32) -> Self {
        let device = &gpu.device;
        use wgpu::TextureSampleType::Float;
        let numbers = Float { filterable: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("erosion"),
            entries: &[
                layout_uniform(0, size_of::<Settings>(), true),
                layout_texture(1, numbers),
                layout_texture(2, numbers),
                layout_texture(3, numbers),
                layout_storage(4, wgpu::TextureFormat::R32Float),
                layout_storage(5, wgpu::TextureFormat::Rg32Float),
            ],
        });
        let route_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("erosion routes"),
            entries: &[
                layout_uniform(0, size_of::<Settings>(), true),
                layout_texture(1, numbers),
                layout_texture(3, numbers),
                layout_storage(7, wgpu::TextureFormat::Rgba32Uint),
            ],
        });
        let flow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("erosion flow"),
            entries: &[
                layout_uniform(0, size_of::<Settings>(), true),
                layout_texture(1, numbers),
                layout_texture(2, numbers),
                layout_texture(3, numbers),
                layout_storage(4, wgpu::TextureFormat::R32Float),
                layout_storage(5, wgpu::TextureFormat::Rg32Float),
                layout_texture(6, wgpu::TextureSampleType::Uint),
            ],
        });
        let gather_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("erosion maps"),
            entries: &[
                layout_uniform(0, 16, false),
                layout_texture(1, numbers),
                layout_texture(2, numbers),
                layout_texture(3, numbers),
                layout_texture(4, numbers),
                layout_storage(5, MAP_FORMAT),
            ],
        });
        let halve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("halve erosion maps"),
            entries: &[layout_texture(6, numbers), layout_storage(7, MAP_FORMAT)],
        });
        let erosion = device.create_shader_module(wgpu::include_wgsl!("erosion.wgsl"));
        let maps_module = device.create_shader_module(wgpu::include_wgsl!("maps.wgsl"));
        let pipeline = |module, layout: &wgpu::BindGroupLayout, entry| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let side = (resolution - 1) / FACTOR + 1;
        let grid = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("erosion grid"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue
            .write_buffer(&grid, 0, bytemuck::cast_slice(&[FACTOR, 0, 0, 0]));
        let levels = MAP_LEVELS.min(side.ilog2() + 1);
        Self {
            size,
            side,
            shrink: pipeline(&erosion, &layout, "shrink"),
            fresh: pipeline(&erosion, &layout, "fresh"),
            begin: pipeline(&erosion, &layout, "begin"),
            route: pipeline(&erosion, &route_layout, "route"),
            flow: pipeline(&erosion, &flow_layout, "flow"),
            crumble: pipeline(&erosion, &layout, "crumble"),
            difference: pipeline(&erosion, &layout, "difference"),
            finish: pipeline(&erosion, &layout, "finish"),
            gather: pipeline(&maps_module, &gather_layout, "gather"),
            halve: pipeline(&maps_module, &halve_layout, "halve"),
            layout,
            route_layout,
            flow_layout,
            gather_layout,
            halve_layout,
            grid,
            done: Vec::new(),
            job: None,
            maps: map(device, "erosion maps", side, levels, MAP_FORMAT),
            blank: true,
        }
    }

    /// Flow, wear and sediment at every sample of the erosion grid: how much
    /// water runs there from 0 to 1, and how many metres of ground it took
    /// away or left. Zero where layers above erosion reshaped the ground.
    pub fn maps(&self) -> &wgpu::Texture {
        &self.maps
    }

    /// The finished erosion for a step, if there is one.
    pub fn eroded(&self, steps: &[Step], index: usize) -> Option<&Eroded> {
        self.done.iter().find(|done| done.key.matches(steps, index))
    }

    /// How much of the erosion under way is done, from 0 to 1.
    pub fn progress(&self) -> Option<f32> {
        let job = self.job.as_ref()?;
        Some(job.done as f32 / job.total.max(1) as f32)
    }

    /// Lets go of everything that these steps don't need.
    pub fn keep(&mut self, steps: &[Step]) {
        let needed = |key: &Key| {
            let mut erosions = steps.iter().enumerate();
            erosions.any(|(index, step)| step.pass == Pass::Erode && key.matches(steps, index))
        };
        self.done.retain(|done| needed(&done.key));
        self.job.take_if(|job| !needed(&job.key));
    }

    /// Works on the erosion of a step for a while. `source` is the terrain
    /// below it. Returns whether the erosion is finished.
    pub fn work(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        steps: &[Step],
        index: usize,
        source: &wgpu::TextureView,
    ) -> bool {
        if self.eroded(steps, index).is_some() {
            return true;
        }
        if !self
            .job
            .as_ref()
            .is_some_and(|job| job.key.matches(steps, index))
        {
            self.job = Some(self.start(gpu, Key::of(steps, index)));
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("erosion"),
            timestamp_writes: None,
        });
        let job = self.job.as_mut().expect("just started");
        if !job.shrunk {
            for (index, level) in job.levels.iter().enumerate() {
                let finer = index.checked_sub(1).map(|finer| view(&job.levels[finer].start));
                let group = group(
                    gpu,
                    &self.layout,
                    &job.settings,
                    index,
                    [finer.as_ref().unwrap_or(source), &view(&level.water[0]), &view(&level.heights[0])],
                    [&view(&level.start), &view(&level.water[1])],
                );
                dispatch(&mut pass, &self.shrink, &group, level.side);
            }
            job.shrunk = true;
            return false;
        }
        let mut budget = CHUNK;
        let mut steps_left = MOST_STEPS;
        loop {
            let count = job.levels.len();
            let index = count - 1 - job.level;
            let level = &job.levels[index];
            let taken = match job.taken {
                Some(taken) => taken,
                None => {
                    // The coarsest level begins with the ground as it is,
                    // every other one with what the coarser level found.
                    let (pipeline, inputs) = match job.levels.get(index + 1) {
                        None => (&self.fresh, [&level.heights[1], &level.water[1]]),
                        Some(coarser) => (&self.begin, [&coarser.heights[1], &coarser.water[job.newest]]),
                    };
                    let group = group(
                        gpu,
                        &self.layout,
                        &job.settings,
                        index,
                        [&view(inputs[0]), &view(inputs[1]), &view(&level.start)],
                        [&view(&level.heights[0]), &view(&level.water[0])],
                    );
                    dispatch(&mut pass, pipeline, &group, level.side);
                    job.newest = 0;
                    job.taken = Some(0);
                    0
                }
            };
            let cells = u64::from(level.side).pow(2);
            let affordable = (budget / cells).min(u64::from(steps_left)) as u32;
            // However large a level is, every chunk takes a step.
            let affordable = if steps_left == MOST_STEPS {
                affordable.max(1)
            } else {
                affordable
            };
            let now = affordable.min(level.steps - taken);
            if now == 0 && taken < level.steps {
                break;
            }
            let offset = (index * STRIDE) as u32;
            let routing = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("erosion routes"),
                layout: &self.route_layout,
                entries: &[
                    slot(0, &job.settings, size_of::<Settings>()),
                    texture_entry(1, &view(&level.heights[0])),
                    texture_entry(3, &view(&level.start)),
                    texture_entry(7, &view(&level.routes)),
                ],
            });
            let groups: Vec<(wgpu::BindGroup, u32)> = (0..2)
                .map(|newest| {
                    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("erosion flow"),
                        layout: &self.flow_layout,
                        entries: &[
                            slot(0, &job.settings, size_of::<Settings>()),
                            texture_entry(1, &view(&level.heights[0])),
                            texture_entry(2, &view(&level.water[newest])),
                            texture_entry(3, &view(&level.start)),
                            texture_entry(4, &view(&level.heights[1])),
                            texture_entry(5, &view(&level.water[1 - newest])),
                            texture_entry(6, &view(&level.routes)),
                        ],
                    });
                    (group, offset)
                })
                .collect();
            let routing = (routing, offset);
            let crumbling = group(
                gpu,
                &self.layout,
                &job.settings,
                index,
                [&view(&level.heights[1]), &view(&level.water[0]), &view(&level.start)],
                [&view(&level.heights[0]), &view(&level.water[1])],
            );
            for _ in 0..now {
                dispatch(&mut pass, &self.route, &routing, level.side);
                dispatch(&mut pass, &self.flow, &groups[job.newest], level.side);
                dispatch(&mut pass, &self.crumble, &crumbling, level.side);
                job.newest = 1 - job.newest;
            }
            let taken = taken + now;
            job.taken = Some(taken);
            budget = budget.saturating_sub(u64::from(now) * cells);
            steps_left -= now;
            job.done += u64::from(now) * cells;
            if taken < level.steps {
                break;
            }
            if index > 0 {
                // What this level changed, for the next one to begin with.
                let group = group(
                    gpu,
                    &self.layout,
                    &job.settings,
                    index,
                    [&view(&level.heights[0]), &view(&level.water[job.newest]), &view(&level.start)],
                    [&view(&level.heights[1]), &view(&level.water[1 - job.newest])],
                );
                dispatch(&mut pass, &self.difference, &group, level.side);
                job.level += 1;
                job.taken = None;
                if steps_left == 0 || budget < cells {
                    break;
                }
                continue;
            }
            // The finest level is done.
            let result = map(&gpu.device, "erosion", self.side, 1, wgpu::TextureFormat::Rg32Float);
            let group = group(
                gpu,
                &self.layout,
                &job.settings,
                index,
                [&view(&level.heights[0]), &view(&level.water[job.newest]), &view(&level.start)],
                [&view(&level.heights[1]), &view(&result)],
            );
            dispatch(&mut pass, &self.finish, &group, level.side);
            drop(pass);
            let job = self.job.take().expect("under way");
            let before = job.levels.into_iter().next().expect("a finest level").start;
            let applied = map(&gpu.device, "where erosion applies", self.side, 1, wgpu::TextureFormat::R32Float);
            self.done.push(Eroded {
                key: job.key,
                result,
                before,
                applied,
            });
            return true;
        }
        false
    }

    /// Prepares the levels for an erosion.
    fn start(&self, gpu: &Gpu, key: Key) -> Job {
        let device = &gpu.device;
        let mut sides = vec![self.side];
        while let Some(&finest) = sides.last()
            && (finest - 1) / 2 + 1 >= COARSEST
        {
            sides.push((finest - 1) / 2 + 1);
        }
        let levels: Vec<Level> = sides
            .iter()
            .map(|&side| {
                let heights = |label| map(device, label, side, 1, wgpu::TextureFormat::R32Float);
                let water = |label| map(device, label, side, 1, wgpu::TextureFormat::Rg32Float);
                Level {
                    side,
                    steps: 48 + side / 8,
                    start: heights("ground before erosion"),
                    heights: [heights("eroded ground"), heights("eroded ground, other")],
                    water: [water("water"), water("water, other")],
                    routes: map(device, "where water goes", side, 1, wgpu::TextureFormat::Rgba32Uint),
                }
            })
            .collect();
        let [amount, deposition, talus, crumbling] = key.settings;
        let mut bytes = vec![0; levels.len() * STRIDE];
        for (index, (level, slot)) in levels.iter().zip(bytes.chunks_mut(STRIDE)).enumerate() {
            let spacing = self.size / (level.side - 1) as f32;
            // Coarser levels only find out where water goes: they can't hold
            // its channels, and would wear down whole slopes instead.
            let finest = f32::from(u8::from(index == 0));
            let settings = Settings {
                side: level.side,
                factor: if index == 0 { FACTOR } else { 2 },
                spacing,
                sea: key.sea,
                erode: finest * CARVING * amount / level.steps as f32,
                settle: SETTLING * deposition,
                talus,
                crumble: finest * 0.0625 * crumbling,
                spread: SPREAD,
                rain: spacing * spacing,
                _pad: [0.0; 2],
            };
            slot[..size_of::<Settings>()].copy_from_slice(bytemuck::bytes_of(&settings));
        }
        let settings = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("erosion settings"),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&settings, 0, &bytes);
        let total = levels
            .iter()
            .map(|level| u64::from(level.side).pow(2) * u64::from(level.steps))
            .sum();
        Job {
            key,
            settings,
            levels,
            shrunk: false,
            level: 0,
            taken: None,
            newest: 0,
            done: 0,
            total,
        }
    }

    /// Brings the maps up to date with the finished terrain: they show the
    /// topmost erosion.
    pub fn gather(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        steps: &[Step],
        heights: &wgpu::TextureView,
    ) {
        let erosions = steps.iter().enumerate().rev();
        let mut erosions = erosions.filter(|(_, step)| step.pass == Pass::Erode);
        let Some(eroded) = erosions.find_map(|(index, _)| self.eroded(steps, index)) else {
            self.clear(gpu);
            return;
        };
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("erosion maps"),
            layout: &self.gather_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.grid.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(heights),
                },
                texture_entry(2, &view(&eroded.result)),
                texture_entry(3, &view(&eroded.before)),
                texture_entry(4, &view(&eroded.applied)),
                texture_entry(5, &self.level(0)),
            ],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("erosion maps"),
            timestamp_writes: None,
        });
        dispatch(&mut pass, &self.gather, &group, self.side);
        for level in 1..self.maps.mip_level_count() {
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("halve erosion maps"),
                layout: &self.halve_layout,
                entries: &[
                    texture_entry(6, &self.level(level - 1)),
                    texture_entry(7, &self.level(level)),
                ],
            });
            dispatch(&mut pass, &self.halve, &group, (self.side >> level).max(1));
        }
        self.blank = false;
    }

    fn level(&self, level: u32) -> wgpu::TextureView {
        self.maps.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    }

    /// Sets the maps to zero, if they aren't already.
    fn clear(&mut self, gpu: &Gpu) {
        if self.blank {
            return;
        }
        for level in 0..self.maps.mip_level_count() {
            let side = (self.side >> level).max(1);
            let zeros = vec![0_u8; side as usize * side as usize * 8];
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    mip_level: level,
                    ..self.maps.as_image_copy()
                },
                &zeros,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 8),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.blank = true;
    }
}

fn group(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    settings: &wgpu::Buffer,
    index: usize,
    [heights_in, water_in, start]: [&wgpu::TextureView; 3],
    [heights_out, water_out]: [&wgpu::TextureView; 2],
) -> (wgpu::BindGroup, u32) {
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("erosion"),
        layout,
        entries: &[
            slot(0, settings, size_of::<Settings>()),
            texture_entry(1, heights_in),
            texture_entry(2, water_in),
            texture_entry(3, start),
            texture_entry(4, heights_out),
            texture_entry(5, water_out),
        ],
    });
    (group, (index * STRIDE) as u32)
}

fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&Default::default())
}

fn texture_entry(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

fn dispatch(
    pass: &mut wgpu::ComputePass<'_>,
    pipeline: &wgpu::ComputePipeline,
    group: &impl Bound,
    side: u32,
) {
    pass.set_pipeline(pipeline);
    group.bind(pass);
    let groups = side.div_ceil(8);
    pass.dispatch_workgroups(groups, groups, 1);
}

/// A bind group, with the offset of its settings if it has some.
trait Bound {
    fn bind(&self, pass: &mut wgpu::ComputePass<'_>);
}

impl Bound for (wgpu::BindGroup, u32) {
    fn bind(&self, pass: &mut wgpu::ComputePass<'_>) {
        pass.set_bind_group(0, &self.0, &[self.1]);
    }
}

impl Bound for wgpu::BindGroup {
    fn bind(&self, pass: &mut wgpu::ComputePass<'_>) {
        pass.set_bind_group(0, self, &[]);
    }
}
