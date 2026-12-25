//! The land from above, for what water mirrors of it beyond the edge of the
//! screen: its colour, and how high it reaches with its trees and houses.

use studio_core::Gpu;

use crate::ground::Ground;

/// Texels along each side.
const SIDE: u32 = 1024;
const LEVELS: u32 = 8;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// While the land keeps changing, a new map is only drawn after so many frames.
const PATIENCE: u32 = 24;

/// What a map was drawn from.
#[derive(Clone, PartialEq)]
pub struct Cause {
    pub heights: wgpu::Texture,
    pub revision: u64,
    /// Numbers that go up when the ground or its plants look different.
    pub splat: u64,
    pub cover: u64,
    pub lots: wgpu::Texture,
}

pub struct LandMap {
    pub view: wgpu::TextureView,
    first: wgpu::TextureView,
    halve: wgpu::ComputePipeline,
    halves: Vec<wgpu::BindGroup>,
    drawn: Option<Cause>,
    waited: u32,
}

impl LandMap {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("land from above"),
            size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let level = |level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/land.wgsl"));
        let halve = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("halve the land"),
            layout: None,
            module: &module,
            entry_point: Some("halve"),
            compilation_options: Default::default(),
            cache: None,
        });
        let halves = (1..LEVELS)
            .map(|index| {
                let entry = |binding, view| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(view),
                };
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("halve the land"),
                    layout: &halve.get_bind_group_layout(0),
                    entries: &[entry(0, &level(index - 1)), entry(1, &level(index))],
                })
            })
            .collect();
        Self {
            view: texture.create_view(&Default::default()),
            first: level(0),
            halve,
            halves,
            drawn: None,
            waited: 0,
        }
    }

    /// Draws the map again if the land has changed, at once if it has to be right
    /// in this frame. `groups` are the frame, the light and the plants.
    pub fn follow(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        ground: &Ground,
        groups: [&wgpu::BindGroup; 3],
        (cause, size): (Cause, f32),
        now: bool,
    ) {
        if self.drawn.as_ref() == Some(&cause) {
            return;
        }
        self.waited += 1;
        if !now && self.drawn.is_some() && self.waited < PATIENCE {
            return;
        }
        self.waited = 0;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("land from above"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.first,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        });
        ground.draw_land(gpu, &mut pass, groups, size);
        drop(pass);
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.halve);
        for (group, level) in self.halves.iter().zip(1..) {
            pass.set_bind_group(0, group, &[]);
            let groups = (SIDE >> level as u32).div_ceil(8);
            pass.dispatch_workgroups(groups, groups, 1);
        }
        self.drawn = Some(cause);
    }

    /// What a pipeline that draws the map writes to.
    pub const fn format() -> wgpu::TextureFormat {
        FORMAT
    }
}
