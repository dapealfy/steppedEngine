//! What a camera is not focused on gets soft, for films: see [`Lens`] and lens.wgsl. Nothing
//! of this runs, or takes any memory, as long as no lens is set.

use bytemuck::{Pod, Zeroable};
use glam::{UVec2, Vec2};
use studio_core::Gpu;

use crate::Lens;
use crate::frame::NEAR;

/// The soft picture is half as wide and as high as the picture, but never has more pixels.
const PIXELS: f32 = 960.0 * 600.0;
/// The widest spots are looked for in squares of so many pixels. Matches lens.wgsl.
const SQUARE: u32 = 16;

/// Matches `Lens` in spots.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LensUniforms {
    focus: f32,
    blur: f32,
    near: f32,
    shake: [f32; 2],
    _pad: [f32; 3],
}

pub struct Softener {
    pub lens: wgpu::Buffer,
    prepare: wgpu::ComputePipeline,
    unsharp: wgpu::ComputePipeline,
    measure: wgpu::ComputePipeline,
    widen: wgpu::ComputePipeline,
    spread: wgpu::ComputePipeline,
    smoothen: wgpu::ComputePipeline,
}

/// The soft parts of pictures of one size.
pub struct Soft {
    /// What is behind the focus, and what is in front of it.
    pub behind: wgpu::TextureView,
    pub before: wgpu::TextureView,
    /// How soft each pixel of the frame is, as it was drawn.
    pub unsharp: wgpu::TextureView,
    /// One for each of the two pictures that take turns.
    prepare: [wgpu::BindGroup; 2],
    finds: wgpu::BindGroup,
    drawn: UVec2,
    measure: wgpu::BindGroup,
    widen: wgpu::BindGroup,
    spread: wgpu::BindGroup,
    smoothen: wgpu::BindGroup,
    size: UVec2,
    squares: UVec2,
}

impl Softener {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lens"),
            source: wgpu::ShaderSource::Wgsl(wgsl!("shaders/spots.wgsl", "shaders/lens.wgsl").into()),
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
        Self {
            lens: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lens"),
                size: size_of::<LensUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            prepare: pipeline("prepare"),
            unsharp: pipeline("unsharp"),
            measure: pipeline("measure"),
            widen: pipeline("widen"),
            spread: pipeline("spread"),
            smoothen: pipeline("smoothen"),
        }
    }

    /// Tells the shaders about the lens, and how far this frame is shaken.
    pub fn set(&self, gpu: &Gpu, lens: Lens, shake: Vec2) {
        let uniforms = LensUniforms {
            focus: lens.focus.max(NEAR),
            blur: lens.blur.max(0.0),
            near: NEAR,
            shake: shake.into(),
            _pad: [0.0; 3],
        };
        gpu.queue.write_buffer(&self.lens, 0, bytemuck::bytes_of(&uniforms));
    }

    /// For two pictures of a size that take turns, and how far away everything in them is, as
    /// the frame was drawn.
    pub fn of(
        &self,
        gpu: &Gpu,
        smooth: &wgpu::Sampler,
        pictures: &[wgpu::TextureView; 2],
        [depth, surface]: [&wgpu::TextureView; 2],
        [size, drawn]: [UVec2; 2],
    ) -> Soft {
        let device = &gpu.device;
        let share = (PIXELS / size.element_product().max(1) as f32).sqrt().min(0.5);
        let size = (size.as_vec2() * share).round().as_uvec2().max(UVec2::ONE);
        let squares = size.map(|it| it.div_ceil(SQUARE));
        let texture = |label, size: UVec2| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let small = texture("small picture", size);
        let unsharp = texture("unsharp", drawn);
        let (own, around) = (texture("widest spots", squares), texture("widest spots around", squares));
        let [spread_behind, spread_before, behind, before] = ["behind, uneven", "before, uneven", "behind", "before"].map(|it| texture(it, size));
        use wgpu::BindingResource::{Sampler, TextureView};
        let group = |pipeline: &wgpu::ComputePipeline, bindings: &[(u32, wgpu::BindingResource<'_>)]| {
            let entries: Vec<_> = (bindings.iter())
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding: *binding, resource: resource.clone() })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lens"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        };
        Soft {
            prepare: pictures.each_ref().map(|picture| {
                let bindings = [
                    (0, self.lens.as_entire_binding()),
                    (1, TextureView(picture)),
                    (2, Sampler(smooth)),
                    (3, TextureView(depth)),
                    (4, TextureView(surface)),
                    (9, TextureView(&small)),
                ];
                group(&self.prepare, &bindings)
            }),
            finds: group(
                &self.unsharp,
                &[
                    (0, self.lens.as_entire_binding()),
                    (1, TextureView(&pictures[0])),
                    (3, TextureView(depth)),
                    (4, TextureView(surface)),
                    (9, TextureView(&unsharp)),
                ],
            ),
            drawn,
            measure: group(&self.measure, &[(5, TextureView(&small)), (9, TextureView(&own))]),
            widen: group(&self.widen, &[(6, TextureView(&own)), (9, TextureView(&around))]),
            spread: group(
                &self.spread,
                &[
                    (5, TextureView(&small)),
                    (6, TextureView(&around)),
                    (9, TextureView(&spread_behind)),
                    (10, TextureView(&spread_before)),
                ],
            ),
            smoothen: group(
                &self.smoothen,
                &[
                    (2, Sampler(smooth)),
                    (5, TextureView(&small)),
                    (6, TextureView(&around)),
                    (7, TextureView(&spread_behind)),
                    (8, TextureView(&spread_before)),
                    (9, TextureView(&behind)),
                    (10, TextureView(&before)),
                ],
            ),
            behind,
            before,
            unsharp,
            size,
            squares,
        }
    }

    /// Works out the soft parts of one of the two pictures.
    pub fn soften(&self, pass: &mut wgpu::ComputePass<'_>, soft: &Soft, picture: usize) {
        let steps = [
            (&self.unsharp, &soft.finds, soft.drawn),
            (&self.prepare, &soft.prepare[picture], soft.size),
            (&self.measure, &soft.measure, soft.squares),
            (&self.widen, &soft.widen, soft.squares),
            (&self.spread, &soft.spread, soft.size),
            (&self.smoothen, &soft.smoothen, soft.size),
        ];
        for (pipeline, group, size) in steps {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(size.x.div_ceil(8), size.y.div_ceil(8), 1);
        }
    }
}
