//! Waves that cars and people make in water: rings where they hit it, wakes
//! behind them, and foam where the water breaks. See ripples.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec4};
use studio_core::Gpu;

/// Cells along each side of the window around the player. Matches ripples.wgsl.
const SIDE: u32 = 512;
/// How wide a cell is, in metres.
const CELL: f32 = 0.1;
/// Bodies that push water aside at the same time. Matches ripples.wgsl.
pub const BODIES: usize = 24;
/// Versions of the picture, each half as large as the one before.
const LEVELS: u32 = 5;
/// Seconds until the water is calm again after the last body has left it.
const CALMS: (f32, f32) = (14.0, 24.0);
/// How far behind a fast hull the water is still white from it at once, and how far to
/// its sides, in metres. Matches ripples.wgsl.
const WASH: f32 = 2.4;
/// The longest time that one step covers, in seconds.
const LONGEST: f32 = 0.1;

/// Something in the water, seen from above: a box whose lower side may lean.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dip {
    /// The same number for the same body in every frame.
    pub key: u32,
    pub middle: Vec2,
    /// Along its length, one metre long.
    pub way: Vec2,
    /// Half its length and width.
    pub half: Vec2,
    /// How deep its middle reaches below the surface, in metres.
    pub depth: f32,
    /// How much deeper it gets with every metre along its length and to its right.
    pub lean: Vec2,
    /// Its own height, which is the most that can be in the water.
    pub most: f32,
    /// How white the water is that it leaves behind once it is fast, from 0 to 1.
    pub churns: f32,
}

/// What happens to the water around the player in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stir<'a> {
    /// The middle of the window that waves are worked out for.
    pub around: Vec2,
    /// How deep the water is there, and which way it flows, in metres a second.
    pub bed: f32,
    pub current: Vec2,
    pub bodies: &'a [Dip],
    /// Since the frame before.
    pub seconds: f32,
}

/// Matches `Body` in ripples.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Body {
    middle: Vec2,
    way: Vec2,
    half: Vec2,
    lean: Vec2,
    depth: f32,
    most: f32,
    edge: f32,
    speed: f32,
    churns: f32,
    _pad: [f32; 3],
}

/// Matches `Now` in ripples.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Now {
    middle: Vec2,
    current: Vec2,
    cell: f32,
    bed: f32,
    seconds: f32,
    count: u32,
    low: Vec2,
    high: Vec2,
    known: f32,
    flees: f32,
    _pad: [f32; 2],
    bodies: [[Body; 2]; BODIES],
}

pub struct Ripples {
    /// Height, slopes and foam. Two take turns: one is read while the other is written.
    maps: [wgpu::TextureView; 2],
    latest: usize,
    now: wgpu::Buffer,
    still: wgpu::Buffer,
    steps: [wgpu::ComputePipeline; 4],
    halve: wgpu::ComputePipeline,
    /// For writing each of the two.
    groups: [wgpu::BindGroup; 2],
    halves: [Vec<wgpu::BindGroup>; 2],
    /// The bodies as they were in the frame before.
    before: Vec<Dip>,
    around: Vec2,
    /// Whether there is water in the window that the next step carries on.
    known: bool,
    /// Seconds since anything was in the water, or nothing while it is still.
    quiet: Option<f32>,
}

impl Dip {
    /// As the water feels it. What is narrow hardly moves the surface, however
    /// deep it reaches, because the water gives way below, too.
    fn body(&self, speed: f32) -> Body {
        let half = self.half.max(Vec2::splat(1.3 * CELL));
        let narrow = self.half.min_element().max(0.01);
        let share = (self.half.x * self.half.y) / (half.x * half.y);
        let felt = share * self.depth.max(0.0) / (1.0 + self.depth.max(0.0) / (1.5 * narrow));
        let scale = if self.depth > 0.0 { felt / self.depth } else { 0.0 };
        Body {
            middle: self.middle,
            way: self.way,
            half,
            lean: self.lean * scale,
            depth: felt,
            most: self.most * scale,
            edge: (0.6 * half.min_element()).clamp(1.3 * CELL, 0.4),
            speed,
            churns: self.churns,
            _pad: [0.0; 3],
        }
    }
}

impl Ripples {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let textures = ["ripples", "ripples, other"].map(|label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
                mip_level_count: LEVELS,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        });
        let level = |texture: &wgpu::Texture, level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let now = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ripples now"),
            size: size_of::<Now>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cells = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: u64::from(SIDE * SIDE) * size_of::<Vec2>() as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let still = cells("ripples");
        let field = cells("ripples on their way");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ripples"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ripples"),
            source: wgpu::ShaderSource::Wgsl(wgsl!("shaders/ripples.wgsl").into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let kept = wgpu::BufferBindingType::Storage { read_only: false };
        let read = |filterable| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let written = wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba16Float,
            view_dimension: wgpu::TextureViewDimension::D2,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ripples"),
            entries: &[
                entry(0, buffer(wgpu::BufferBindingType::Uniform)),
                entry(1, buffer(kept)),
                entry(2, buffer(kept)),
                entry(3, read(true)),
                entry(4, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(5, written),
            ],
        });
        let halving = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("halve ripples"),
            entries: &[entry(6, read(false)), entry(7, written)],
        });
        let pipeline = |entry: &str, group: &wgpu::BindGroupLayout| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        use wgpu::BindingResource::{Sampler, TextureView};
        let groups = [0, 1].map(|written: usize| {
            let resources = [
                now.as_entire_binding(),
                still.as_entire_binding(),
                field.as_entire_binding(),
                TextureView(&level(&textures[1 - written], 0)),
                Sampler(&sampler),
                TextureView(&level(&textures[written], 0)),
            ];
            let entries: Vec<_> = resources
                .into_iter()
                .zip(0..)
                .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ripples"),
                layout: &layout,
                entries: &entries,
            })
        });
        let halves = [0, 1].map(|written: usize| {
            (1..LEVELS)
                .map(|coarser| {
                    let texture = &textures[written];
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("halve ripples"),
                        layout: &halving,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 6,
                                resource: TextureView(&level(texture, coarser - 1)),
                            },
                            wgpu::BindGroupEntry { binding: 7, resource: TextureView(&level(texture, coarser)) },
                        ],
                    })
                })
                .collect()
        });
        Self {
            steps: ["rows_apart", "columns", "rows_together", "show"].map(|it| pipeline(it, &layout)),
            halve: pipeline("halve", &halving),
            maps: [0, 1].map(|index: usize| textures[index].create_view(&Default::default())),
            latest: 0,
            groups,
            halves,
            now,
            still,
            before: Vec::new(),
            around: Vec2::ZERO,
            known: false,
            quiet: None,
        }
    }

    /// What the water reads: height, slopes and foam of every cell.
    pub fn map(&self) -> &wgpu::TextureView {
        &self.maps[self.latest]
    }

    /// Where that lies: its north-western corner, its width in metres, and how
    /// much of it to show, from 0 to 1. Matches `Water` in water_engine.wgsl.
    pub fn window(&self) -> Vec4 {
        let Some(quiet) = self.quiet else { return Vec4::ZERO };
        let wide = CELL * SIDE as f32;
        let corner = self.around - 0.5 * wide;
        let shown = 1.0 - ((quiet - CALMS.0) / (CALMS.1 - CALMS.0)).clamp(0.0, 1.0);
        Vec4::new(corner.x, corner.y, wide, shown)
    }

    /// Smooths the water at once, as if nothing had ever touched it.
    pub fn settle(&mut self) {
        self.quiet = None;
        self.known = false;
        self.before.clear();
    }

    /// Moves the water on. Costs nothing while nothing has touched it.
    pub fn stir(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, stir: &Stir<'_>) {
        let wet = stir.bodies.iter().any(|it| it.depth > 0.0);
        let seconds = stir.seconds.clamp(0.0, LONGEST);
        self.quiet = match self.quiet {
            _ if wet => Some(0.0),
            Some(quiet) if quiet + seconds < CALMS.1 => Some(quiet + seconds),
            _ => None,
        };
        // In another place there is other water.
        let gone = self.around.distance(stir.around) > 0.25 * CELL * SIDE as f32;
        if self.quiet.is_none() || gone || !self.known {
            encoder.clear_buffer(&self.still, 0, None);
            self.before.clear();
            self.known = false;
        }
        if self.quiet.is_none() || seconds == 0.0 {
            return;
        }
        let flees = if self.known { self.around.distance(stir.around) / seconds } else { 0.0 };
        self.around = stir.around;

        let mut now = Now {
            middle: stir.around,
            current: stir.current,
            cell: CELL,
            bed: stir.bed.max(0.08),
            seconds,
            count: 0,
            low: Vec2::MAX,
            high: Vec2::MIN,
            known: f32::from(self.known),
            flees,
            _pad: [0.0; 2],
            bodies: Zeroable::zeroed(),
        };
        let mut add = |was: &Dip, is: &Dip| {
            if now.count as usize == BODIES || (was.depth <= 0.0 && is.depth <= 0.0) {
                return;
            }
            let speed = ((is.middle - was.middle) / seconds - stir.current).length();
            let pair = [was.body(speed), is.body(speed)];
            for body in pair {
                let behind = if body.churns > 0.0 { WASH } else { 0.0 };
                let reach = Vec2::splat(body.half.length() + stir.current.length() * seconds + 2.0 * CELL + behind);
                now.low = now.low.min(body.middle - reach);
                now.high = now.high.max(body.middle + reach);
            }
            now.bodies[now.count as usize] = pair;
            now.count += 1;
        };
        for is in stir.bodies {
            let was = self.before.iter().find(|it| it.key == is.key);
            // What was not in the water before has just fallen into it.
            add(was.unwrap_or(&Dip { depth: 0.0, ..*is }), is);
        }
        for was in &self.before {
            if !stir.bodies.iter().any(|it| it.key == was.key) {
                add(was, &Dip { depth: 0.0, ..*was });
            }
        }
        self.before = stir.bodies.to_vec();
        gpu.queue.write_buffer(&self.now, 0, bytemuck::bytes_of(&now));

        let next = 1 - self.latest;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ripples"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.groups[next], &[]);
        let lines = SIDE / 2;
        for (pipeline, groups) in self.steps.iter().zip([(lines, 1), (lines + 1, 1), (lines, 1), (SIDE / 8, SIDE / 8)]) {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(groups.0, groups.1, 1);
        }
        pass.set_pipeline(&self.halve);
        for (group, level) in self.halves[next].iter().zip(1_u32..) {
            let groups = (SIDE >> level).div_ceil(8);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(groups, groups, 1);
        }
        self.latest = next;
        self.known = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;

    /// A body that is narrow or lies on the surface has to push less water than a
    /// broad one that reaches deep.
    #[test]
    fn broad_bodies_push_more_water() {
        let car = Dip { half: vec2(1.8, 0.8), way: Vec2::X, depth: 0.45, most: 0.6, ..Dip::default() };
        let leg = Dip { half: vec2(0.07, 0.07), ..car };
        let volume = |it: &Dip| {
            let body = it.body(0.0);
            body.depth * body.half.x * body.half.y
        };
        assert!(volume(&car) > 100.0 * volume(&leg));
        assert!(car.body(0.0).depth < car.depth);
        assert_eq!(Dip { depth: 0.0, ..car }.body(0.0).depth, 0.0);
    }
}
