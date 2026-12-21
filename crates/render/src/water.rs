//! Draws the sea and the lakes. See water.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::Vec2;
use studio_core::{Gpu, Pool};

/// Matches water.wgsl: 48 rings of 96 quads, two triangles each.
const SEA_VERTICES: u32 = 48 * 96 * 6;

/// A piece of a lake. Matches `Strip` in water.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Strip {
    low: Vec2,
    high: Vec2,
    level: f32,
}

pub struct Water {
    sea: wgpu::RenderPipeline,
    lake: wgpu::RenderPipeline,
    strips: wgpu::Buffer,
    count: u32,
}

impl Water {
    /// `layout` is the one of the ground, which is drawn in the same pass.
    pub fn new(
        gpu: &Gpu,
        layout: &wgpu::PipelineLayout,
        target: wgpu::TextureFormat,
        depth: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        let source = concat!(
            include_str!("shaders/frame.wgsl"),
            include_str!("shaders/atmosphere.wgsl"),
            include_str!("shaders/clouds.wgsl"),
            include_str!("shaders/light.wgsl"),
            include_str!("shaders/noise.wgsl"),
            include_str!("shaders/water.wgsl"),
        );
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("water"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = |vertex, buffers: &[Option<wgpu::VertexBufferLayout<'_>>]| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("shade_water"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            sea: pipeline("sea", &[]),
            lake: pipeline(
                "lake",
                &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Strip>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x2, 1 => Float32x2, 2 => Float32
                    ],
                })],
            ),
            strips: strip_buffer(device, 1024),
            count: 0,
        }
    }

    /// Chooses the lakes that the next draw shows.
    pub fn upload(&mut self, gpu: &Gpu, pools: &[Pool]) {
        let strips: Vec<Strip> = pools
            .iter()
            .flat_map(|pool| {
                pool.strips.iter().map(|&[low, high]| Strip {
                    low,
                    high,
                    level: pool.surface,
                })
            })
            .collect();
        if size_of_val(strips.as_slice()) as u64 > self.strips.size() {
            self.strips = strip_buffer(&gpu.device, strips.len().next_power_of_two());
        }
        gpu.queue
            .write_buffer(&self.strips, 0, bytemuck::cast_slice(&strips));
        self.count = strips.len() as u32;
    }

    /// Expects the frame, the terrain maps and the light to be bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, with_sea: bool) {
        if self.count > 0 {
            pass.set_pipeline(&self.lake);
            pass.set_vertex_buffer(0, self.strips.slice(..));
            pass.draw(0..6, 0..self.count);
        }
        if with_sea {
            pass.set_pipeline(&self.sea);
            pass.draw(0..SEA_VERTICES, 0..1);
        }
    }
}

fn strip_buffer(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("strips of lakes"),
        size: (count * size_of::<Strip>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
