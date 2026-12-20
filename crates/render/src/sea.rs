//! Draws the sea. See sea.wgsl.

use studio_core::Gpu;

/// Matches sea.wgsl: 48 rings of 96 quads, two triangles each.
const VERTICES: u32 = 48 * 96 * 6;

pub struct Sea {
    pipeline: wgpu::RenderPipeline,
}

impl Sea {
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
            include_str!("shaders/light.wgsl"),
            include_str!("shaders/noise.wgsl"),
            include_str!("shaders/sea.wgsl"),
        );
        let module = gpu
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("sea"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sea"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("sea"),
                    compilation_options: Default::default(),
                    buffers: &[],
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
                    entry_point: Some("shade_sea"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            });
        Self { pipeline }
    }

    /// Expects the frame, the terrain maps and the light to be bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..VERTICES, 0..1);
    }
}
