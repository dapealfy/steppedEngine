//! Cuts, as in a film: nothing of the picture before one is left in the picture after it,
//! unless it is to fade out over it.

use glam::UVec2;
use studio_core::Gpu;

/// Draws the kept picture over the new one, wherever on the screen that is: between the bars
/// of a film it does not begin at the top.
const SOURCE: &str = "
@group(0) @binding(0) var kept: texture_2d<f32>;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Varyings(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y));
}

@fragment
fn linger(in: Varyings) -> @location(0) vec4f {
    return vec4f(textureLoad(kept, vec2i(in.uv * vec2f(textureDimensions(kept))), 0).rgb, 1.0);
}
";

pub struct Cut {
    pipeline: wgpu::RenderPipeline,
    format: wgpu::TextureFormat,
    kept: Option<Kept>,
    /// How much of the kept picture is still seen, from 0 to 1.
    pub share: f32,
}

/// A finished picture, as large as it was shown.
struct Kept {
    size: UVec2,
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Cut {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("linger"),
            source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
        });
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::OneMinusConstant,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("linger"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("cover"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("linger"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState { color: over, alpha: over }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, format, kept: None, share: 0.0 }
    }

    /// Keeps the picture that `draws` puts into a pass, `size` pixels large.
    pub fn keep(&mut self, gpu: &Gpu, size: UVec2, draws: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        if self.kept.as_ref().is_none_or(|it| it.size != size) {
            self.kept = Some(self.room(gpu, size));
        }
        let Some(kept) = &self.kept else { return };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        draws(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("the picture before a cut"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &kept.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        }));
        gpu.queue.submit([encoder.finish()]);
    }

    fn room(&self, gpu: &Gpu, size: UVec2) -> Kept {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("the picture before a cut"),
            size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("the picture before a cut"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }],
        });
        Kept { size, view, group }
    }

    /// Lays what is left of it over a new picture of the same size.
    pub fn show(&self, pass: &mut wgpu::RenderPass<'_>, size: UVec2) {
        let Some(kept) = self.kept.as_ref().filter(|it| it.size == size && self.share > 0.0) else { return };
        let share = f64::from(self.share.min(1.0));
        pass.set_pipeline(&self.pipeline);
        pass.set_blend_constant(wgpu::Color { r: share, g: share, b: share, a: share });
        pass.set_bind_group(0, &kept.group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Nobody needs it any more.
    pub fn forget(&mut self) {
        (self.kept, self.share) = (None, 0.0);
    }
}
