//! The maps behind the sky and its light. See sky_maps.wgsl.

use studio_core::Gpu;

/// Matches `Light` in light.wgsl: the sun and the exposure, then nine colours.
const LIGHT_BYTES: u64 = 16 + 9 * 16;

pub struct Sky {
    pub transmittance: wgpu::TextureView,
    pub sky: wgpu::TextureView,
    pub air: wgpu::TextureView,
    pub light: wgpu::Buffer,
    every_frame: [Filling; 3],
}

/// A compute pass that fills one map.
struct Filling {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    groups: [u32; 3],
}

impl Sky {
    pub fn new(gpu: &Gpu, frame: &wgpu::Buffer, smooth: &wgpu::Sampler) -> Self {
        let device = &gpu.device;
        let map = |label, width, height, depth_or_array_layers| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: if depth_or_array_layers > 1 {
                    wgpu::TextureDimension::D3
                } else {
                    wgpu::TextureDimension::D2
                },
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        let transmittance = map("transmittance", 256, 64, 1);
        let bounced = map("bounced light", 32, 32, 1);
        let sky = map("sky", 192, 108, 1);
        let air = map("air", 32, 32, 32);
        let light = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light"),
            size: LIGHT_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });

        let source = concat!(
            include_str!("shaders/frame.wgsl"),
            include_str!("shaders/atmosphere.wgsl"),
            include_str!("shaders/sky_maps.wgsl"),
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sky maps"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        use wgpu::BindingResource::{Sampler, TextureView};
        let from_frame = (0, frame.as_entire_binding());
        let sampled = (1, Sampler(smooth));
        let from_transmittance = (2, TextureView(&transmittance));
        let from_bounced = (3, TextureView(&bounced));
        let filling = |entry, bindings: &[(u32, wgpu::BindingResource<'_>)], groups| {
            Filling::new(device, &module, entry, bindings, groups)
        };

        let constant = [
            filling(
                "fill_transmittance",
                &[(5, TextureView(&transmittance))],
                [32, 8, 1],
            ),
            filling(
                "fill_bounced",
                &[
                    sampled.clone(),
                    from_transmittance.clone(),
                    (5, TextureView(&bounced)),
                ],
                [4, 4, 1],
            ),
        ];
        let lit_air = [
            from_frame.clone(),
            sampled.clone(),
            from_transmittance,
            from_bounced,
        ];
        let with = |binding| [&lit_air[..], &[binding]].concat();
        let every_frame = [
            filling("fill_sky", &with((5, TextureView(&sky))), [24, 14, 1]),
            filling("fill_air", &with((6, TextureView(&air))), [4, 4, 1]),
            filling(
                "fill_light",
                &[
                    from_frame,
                    sampled,
                    (2, TextureView(&transmittance)),
                    (4, TextureView(&sky)),
                    (7, light.as_entire_binding()),
                ],
                [1, 1, 1],
            ),
        ];

        let mut encoder = device.create_command_encoder(&Default::default());
        for filling in &constant {
            filling.run(&mut encoder.begin_compute_pass(&Default::default()));
        }
        gpu.queue.submit([encoder.finish()]);

        drop(constant);
        Self {
            every_frame,
            transmittance,
            sky,
            air,
            light,
        }
    }

    /// Brings the maps up to date with the sun and the camera.
    pub fn update(&self, pass: &mut wgpu::ComputePass<'_>) {
        for filling in &self.every_frame {
            filling.run(pass);
        }
    }
}

impl Filling {
    fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        entry: &str,
        bindings: &[(u32, wgpu::BindingResource<'_>)],
        groups: [u32; 3],
    ) -> Self {
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: None,
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        });
        let entries: Vec<_> = bindings
            .iter()
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: resource.clone(),
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(entry),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        Self {
            pipeline,
            group,
            groups,
        }
    }

    fn run(&self, pass: &mut wgpu::ComputePass<'_>) {
        let [x, y, z] = self.groups;
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.dispatch_workgroups(x, y, z);
    }
}
