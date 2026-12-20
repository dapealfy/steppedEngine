//! Draws a scene with wgpu. Knows nothing about windows or the interface.

mod camera;
mod gpu;
mod readback;
mod timer;

use bytemuck::{Pod, Zeroable};
use glam::{UVec2, Vec3};
use studio_core::Scene;

pub use camera::Camera;
pub use gpu::Gpu;
pub use readback::read_texture;
pub use timer::GpuTimer;

/// Light is added up in linear HDR and encoded for the display at the very end.
const SCENE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// How to look at a scene.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub camera: Camera,
    pub grid: bool,
}

pub struct Renderer {
    output_format: wgpu::TextureFormat,
    scene_pipeline: wgpu::RenderPipeline,
    output_pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    uniforms_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    image: Option<Image>,
}

/// The scene at its own resolution, before it is scaled into place.
struct Image {
    size: UVec2,
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

/// Matches `View` in view.wgsl, where a `vec3f` starts on a multiple of 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    eye: Vec3,
    half_size: f32,
    right: Vec3,
    grid: f32,
    up: Vec3,
    _up: f32,
    forward: Vec3,
    _forward: f32,
    sun: Vec3,
    _sun: f32,
}

impl Uniforms {
    fn new(scene: &Scene, view: &View, aspect: f32) -> Self {
        let camera = &view.camera;
        let half_height = (camera.fov * 0.5).tan();
        Self {
            eye: camera.eye,
            half_size: scene.size * 0.5,
            right: camera.right() * half_height * aspect,
            grid: f32::from(view.grid),
            up: camera.up() * half_height,
            _up: 0.0,
            forward: camera.forward(),
            _forward: 0.0,
            sun: scene.sun.direction(),
            _sun: 0.0,
        }
    }
}

impl Renderer {
    /// `output_format` is what [`Renderer::show`] draws onto. It must not be an
    /// sRGB format, because the shader does that encoding itself.
    pub fn new(gpu: &Gpu, output_format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let scene_pipeline = full_image_pipeline(
            device,
            "scene",
            include_str!("view.wgsl"),
            "draw",
            SCENE_FORMAT,
        );
        let output_pipeline = full_image_pipeline(
            device,
            "output",
            include_str!("output.wgsl"),
            "encode",
            output_format,
        );
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("view"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniforms_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("view"),
            layout: &scene_pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            output_format,
            scene_pipeline,
            output_pipeline,
            uniforms,
            uniforms_group,
            sampler,
            image: None,
        }
    }

    /// Draws the scene into the renderer's own image, `size` pixels large.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        view: &View,
        size: UVec2,
        timing: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) {
        let uniforms = Uniforms::new(scene, view, size.x as f32 / size.y as f32);
        gpu.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));

        if self.image.as_ref().is_none_or(|image| image.size != size) {
            self.image = Some(self.new_image(gpu, size));
        }
        let image = self.image.as_ref().expect("it was just made");
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &image.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            timestamp_writes: timing,
            ..Default::default()
        });
        pass.set_pipeline(&self.scene_pipeline);
        pass.set_bind_group(0, &self.uniforms_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Scales the image drawn last into the viewport set on `pass`.
    pub fn show(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(image) = &self.image {
            pass.set_pipeline(&self.output_pipeline);
            pass.set_bind_group(0, &image.group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Draws a picture on its own and returns its pixels in the output format, from the top.
    pub fn picture(&mut self, gpu: &Gpu, scene: &Scene, view: &View, size: UVec2) -> Vec<u8> {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            ..image_descriptor("picture", size, self.output_format)
        });
        let target = texture.create_view(&Default::default());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.draw(gpu, &mut encoder, scene, view, size, None);
        self.show(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("picture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        }));
        gpu.queue.submit([encoder.finish()]);
        read_texture(gpu, &texture)
    }

    fn new_image(&self, gpu: &Gpu, size: UVec2) -> Image {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            ..image_descriptor("scene", size, SCENE_FORMAT)
        });
        let view = texture.create_view(&Default::default());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &self.output_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Image { size, view, group }
    }
}

fn image_descriptor(
    label: &str,
    size: UVec2,
    format: wgpu::TextureFormat,
) -> wgpu::TextureDescriptor<'_> {
    wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::empty(),
        view_formats: &[],
    }
}

/// A pipeline whose vertex shader, `cover`, fills the whole image.
fn full_image_pipeline(
    device: &wgpu::Device,
    label: &str,
    source: &str,
    fragment: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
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
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}
