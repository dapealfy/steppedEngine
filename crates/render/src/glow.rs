//! What a lens and an eye make of a picture in Play: the glow around bright places, the glare
//! of the sun, an exposure that follows what one looks at, and how fast everything moves, for
//! the streaks that fast things leave (output.wgsl). See glow.wgsl.

use glam::UVec2;
use studio_core::Gpu;

/// How often the glow gets half as large again.
const LEVELS: u32 = 6;
/// The first one is so many times smaller than the picture.
const SMALLER: u32 = 4;
/// Matches `Eye` in glow.wgsl.
pub const EYE_BYTES: u64 = 48;
/// How wide the squares are whose fastest pixel is looked for. Matches glow.wgsl.
const SQUARE: u32 = 24;

pub struct Glow {
    gather: wgpu::ComputePipeline,
    shrink: wgpu::ComputePipeline,
    spill: wgpu::ComputePipeline,
    dazzle: wgpu::ComputePipeline,
    adapt: wgpu::ComputePipeline,
    hurry: wgpu::ComputePipeline,
    alarm: wgpu::ComputePipeline,
    /// How far the eye is open. It stays the same when the window changes its size.
    pub eye: wgpu::Buffer,
}

/// The glow of a picture of one size.
pub struct Halo {
    /// All of it together, a quarter as wide and high as the picture.
    pub view: wgpu::TextureView,
    /// One for each of the two pictures that take turns.
    gather: [wgpu::BindGroup; 2],
    shrink: Vec<wgpu::BindGroup>,
    /// From the widest up.
    spill: Vec<wgpu::BindGroup>,
    /// One for each of the two pictures.
    dazzle: [wgpu::BindGroup; 2],
    adapt: wgpu::BindGroup,
    sizes: Vec<UVec2>,
    /// How fast the fastest things around each square of the picture move.
    pub speeds: wgpu::TextureView,
    hurry: [wgpu::BindGroup; 2],
    alarm: wgpu::BindGroup,
    squares: UVec2,
}

impl Glow {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glow"),
            source: wgpu::ShaderSource::Wgsl(wgsl!("shaders/frame.wgsl", "shaders/motion.wgsl", "shaders/glow.wgsl").into()),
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
            gather: pipeline("gather"),
            shrink: pipeline("shrink"),
            spill: pipeline("spill"),
            dazzle: pipeline("dazzle"),
            adapt: pipeline("adapt"),
            hurry: pipeline("hurry"),
            alarm: pipeline("alarm"),
            eye: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("eye"),
                size: EYE_BYTES,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    /// For two pictures of a size that take turns.
    pub fn of(
        &self,
        gpu: &Gpu,
        frame: &wgpu::Buffer,
        smooth: &wgpu::Sampler,
        pictures: &[wgpu::TextureView; 2],
        size: UVec2,
    ) -> Halo {
        let device = &gpu.device;
        let first = (size / SMALLER).max(UVec2::ONE);
        let levels = LEVELS.min(first.min_element().ilog2() + 1);
        let sizes: Vec<_> = (0..levels).map(|level| (first >> level).max(UVec2::ONE)).collect();
        let chain = |label| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: first.x, height: first.y, depth_or_array_layers: 1 },
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            (0..levels)
                .map(|level| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect::<Vec<_>>()
        };
        let (shrunk, spilt) = (chain("glow, shrunk"), chain("glow"));
        let squares = size.map(|it| it.div_ceil(SQUARE));
        let speeds = |label| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: squares.x, height: squares.y, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let (own, around) = (speeds("speeds"), speeds("speeds around"));
        use wgpu::BindingResource::{Sampler, TextureView};
        let group = |pipeline: &wgpu::ComputePipeline, bindings: &[(u32, wgpu::BindingResource<'_>)]| {
            let entries: Vec<_> = (bindings.iter())
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding: *binding, resource: resource.clone() })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("glow"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        };
        let last = levels as usize - 1;
        Halo {
            gather: pictures.each_ref().map(|picture| {
                group(&self.gather, &[(1, TextureView(picture)), (3, TextureView(&shrunk[0])), (4, Sampler(smooth))])
            }),
            shrink: (0..last)
                .map(|level| {
                    let bindings = [(1, TextureView(&shrunk[level])), (3, TextureView(&shrunk[level + 1])), (4, Sampler(smooth))];
                    group(&self.shrink, &bindings)
                })
                .collect(),
            spill: (0..last)
                .rev()
                .map(|level| {
                    // The widest one has nothing below it that it could take in.
                    let below = if level + 1 == last { &shrunk[last] } else { &spilt[level + 1] };
                    let bindings = [
                        (1, TextureView(&shrunk[level])),
                        (2, TextureView(below)),
                        (3, TextureView(&spilt[level])),
                        (4, Sampler(smooth)),
                    ];
                    group(&self.spill, &bindings)
                })
                .collect(),
            dazzle: pictures.each_ref().map(|picture| {
                let bindings = [
                    (0, frame.as_entire_binding()),
                    (1, TextureView(picture)),
                    (4, Sampler(smooth)),
                    (5, self.eye.as_entire_binding()),
                ];
                group(&self.dazzle, &bindings)
            }),
            adapt: group(
                &self.adapt,
                &[
                    (0, frame.as_entire_binding()),
                    (1, TextureView(&shrunk[last.min(4)])),
                    (5, self.eye.as_entire_binding()),
                ],
            ),
            view: if last == 0 { shrunk[0].clone() } else { spilt[0].clone() },
            sizes,
            hurry: pictures.each_ref().map(|picture| {
                group(&self.hurry, &[(1, TextureView(picture)), (3, TextureView(&own)), (4, Sampler(smooth))])
            }),
            alarm: group(&self.alarm, &[(1, TextureView(&own)), (3, TextureView(&around))]),
            speeds: around,
            squares,
        }
    }

    /// Works out the glow of one of the two pictures, how much the sun glares in it, and how far
    /// the eye opens for it.
    pub fn shine(&self, pass: &mut wgpu::ComputePass<'_>, halo: &Halo, picture: usize) {
        let mut run = |pipeline, group: &wgpu::BindGroup, size: UVec2| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(size.x.div_ceil(8), size.y.div_ceil(8), 1);
        };
        run(&self.gather, &halo.gather[picture], halo.sizes[0]);
        for (group, &size) in halo.shrink.iter().zip(&halo.sizes[1..]) {
            run(&self.shrink, group, size);
        }
        for (group, &size) in halo.spill.iter().zip(halo.sizes.iter().rev().skip(1)) {
            run(&self.spill, group, size);
        }
        run(&self.dazzle, &halo.dazzle[picture], UVec2::ONE);
        run(&self.adapt, &halo.adapt, UVec2::ONE);
        run(&self.hurry, &halo.hurry[picture], 2 * halo.squares);
        run(&self.alarm, &halo.alarm, halo.squares);
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, vec2};
    use wgpu::util::DeviceExt;

    use super::*;

    /// Puts motions into a picture and takes them out again, as history.wgsl and
    /// output.wgsl do.
    #[test]
    fn motion_survives_in_the_alpha_of_a_picture() {
        const COUNT: u32 = 200;
        const FASTEST: f32 = 0.08;
        const TEST: &str = "
            @group(0) @binding(0) var<storage, read_write> list: array<vec2f>;
            @group(0) @binding(1) var made: texture_storage_2d<rgba16float, write>;
            @group(0) @binding(2) var found: texture_2d<f32>;
            @compute @workgroup_size(1)
            fn put(@builtin(global_invocation_id) id: vec3u) {
                textureStore(made, id.xy, vec4f(vec3f(0.0), motion(list[id.x])));
            }
            @compute @workgroup_size(1)
            fn take(@builtin(global_invocation_id) id: vec3u) {
                let alpha = textureLoad(found, id.xy, 0).a;
                let by = moved_by(alpha);
                // Read four at a time it has to be the same, wherever among them it is.
                var place = vec4f(motion(vec2f(0.01, -0.02)));
                place[id.x % 4u] = alpha;
                let four = four_moved_by(place);
                let same = all(abs(by - vec2f(four[0][id.x % 4u], four[1][id.x % 4u])) < vec2f(1e-6));
                list[id.x] = select(vec2f(9.0), by, same);
            }";
        let gpu = Gpu::open().expect("this test needs a GPU");
        let device = &gpu.device;
        // All around, from standing still to a little faster than the fastest.
        let motions: Vec<Vec2> = (0..COUNT)
            .map(|index| Vec2::from_angle(index as f32 * 2.4) * FASTEST * 1.1 * (index as f32 / COUNT as f32).powi(3))
            .collect();
        let list = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("motions"),
            contents: bytemuck::cast_slice(&motions),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        });
        let back = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("motions, read back"),
            size: list.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let picture = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("motions"),
                size: wgpu::Extent3d { width: COUNT, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("motions"),
            source: wgpu::ShaderSource::Wgsl(format!("{}{TEST}", include_str!("shaders/motion.wgsl")).into()),
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        for (entry, binding) in [("put", 1), ("take", 2)] {
            let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(entry),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: list.as_entire_binding() },
                    wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(&picture) },
                ],
            });
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(COUNT, 1, 1);
        }
        encoder.copy_buffer_to_buffer(&list, 0, &back, 0, list.size());
        gpu.queue.submit([encoder.finish()]);
        back.map_async(wgpu::MapMode::Read, .., |result| result.expect("it can be read"));
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU answers");
        let bytes = back.get_mapped_range(..).expect("it is there");
        let found: &[Vec2] = bytemuck::cast_slice(&bytes);

        assert_eq!(found[0], Vec2::ZERO, "what stands still stays still");
        for (&motion, &found) in motions.iter().zip(found) {
            let motion = motion.clamp(Vec2::splat(-FASTEST), Vec2::splat(FASTEST));
            // Slow ones are kept more exactly: to a tenth of a pixel or so.
            let steps = |it: f32| FASTEST * ((it.abs() / FASTEST).sqrt() + 0.01) / 63.0;
            let wrong = (motion - found).abs();
            assert!(wrong.cmple(vec2(steps(motion.x), steps(motion.y))).all(), "{motion} became {found}");
        }
    }
}
