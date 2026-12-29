//! The maps behind the sky and its light. See sky_maps.wgsl.

use studio_core::Gpu;

/// Matches `Light` in light.wgsl: the sun with the exposure, the ground, nine colours for
/// the sky, and what falls on clouds and on the ice above them.
const LIGHT_BYTES: u64 = 13 * 16;
/// Texels along each side of the map with the shadows of clouds. The smallest
/// wisps are some 120 m wide.
const CLOUD_MAP: u32 = 640;

pub struct Sky {
    pub transmittance: wgpu::TextureView,
    pub sky: wgpu::TextureView,
    pub air: wgpu::TextureView,
    /// How thick the clouds are in front of the sun.
    pub clouds: wgpu::TextureView,
    pub light: wgpu::Buffer,
    every_frame: [Filling; 3],
    fill_clouds: Filling,
    /// What the shadows of the clouds were last worked out for.
    cloudy: Option<Weather>,
}

/// Everything that moves the shadows of clouds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    pub time: f32,
    pub sun: glam::Vec3,
    pub clouds: f32,
    pub sky_engine: bool,
    /// How large the world is, in metres.
    pub size: f32,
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
        let dusky_transmittance = map("transmittance at dusk", 256, 64, 1);
        let dusky_bounced = map("bounced light at dusk", 64, 32, 1);
        let sky = map("sky", 192, 108, 1);
        let air = map("air", 32, 32, 32);
        let clouds = map("shadows of clouds", CLOUD_MAP, CLOUD_MAP, 1);
        let light = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light"),
            size: LIGHT_BYTES,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::UNIFORM
                | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/sky_maps.wgsl",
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
                    (8, TextureView(&dusky_transmittance)),
                ],
                [4, 4, 1],
            ),
            filling("fill_dusky_transmittance", &[(5, TextureView(&dusky_transmittance))], [32, 8, 1]),
            filling(
                "fill_dusky_bounced",
                &[
                    sampled.clone(),
                    from_transmittance.clone(),
                    (5, TextureView(&dusky_bounced)),
                    (8, TextureView(&dusky_transmittance)),
                ],
                [8, 4, 1],
            ),
        ];
        let lit_air = [
            from_frame.clone(),
            sampled.clone(),
            from_transmittance,
            from_bounced,
            (8, TextureView(&dusky_transmittance)),
            (9, TextureView(&dusky_bounced)),
        ];
        let with = |binding| [&lit_air[..], &[binding]].concat();
        let fill_clouds = filling(
            "fill_clouds",
            &[from_frame.clone(), (5, TextureView(&clouds))],
            [CLOUD_MAP / 8, CLOUD_MAP / 8, 1],
        );
        let every_frame = [
            filling("fill_sky", &with((5, TextureView(&sky))), [24, 14, 1]),
            filling(
                "fill_air",
                &[
                    &lit_air[..],
                    &[
                        (4, TextureView(&sky)),
                        (6, TextureView(&air)),
                        (10, TextureView(&clouds)),
                    ],
                ]
                .concat(),
                [4, 4, 1],
            ),
            filling(
                "fill_light",
                &[
                    from_frame,
                    sampled,
                    (2, TextureView(&transmittance)),
                    (4, TextureView(&sky)),
                    (7, light.as_entire_binding()),
                    (8, TextureView(&dusky_transmittance)),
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
            fill_clouds,
            cloudy: None,
            transmittance,
            sky,
            air,
            clouds,
            light,
        }
    }

    /// Brings the maps up to date with the sun and the camera.
    pub fn update(&mut self, pass: &mut wgpu::ComputePass<'_>, now: Weather) {
        /// Seconds in which a cloud drifts by a tenth of a texel.
        const STILL: f32 = 0.3;
        let same = |last: Weather| (last.time - now.time).abs() < STILL && Weather { time: now.time, ..last } == now;
        if !self.cloudy.is_some_and(same) {
            self.fill_clouds.run(pass);
            self.cloudy = Some(now);
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;
    use crate::frame::{self, FrameUniforms};
    use glam::{Vec3, vec3};
    use studio_core::Sun;

    /// What falls on level ground from the sun, as if it stood overhead, and from the sky.
    fn daylight(elevation: f32) -> (Vec3, Vec3) {
        let gpu = Gpu::open().expect("these tests need a GPU");
        let camera = Camera::looking_at(vec3(0.0, 100.0, 0.0), vec3(0.0, 100.0, -1.0));
        let sun = Sun {
            azimuth: 90.0,
            elevation,
        }
        .direction();
        let uniforms = FrameUniforms {
            view_projection: frame::view_projection(&camera, 1.0),
            eye: camera.eye,
            forward: camera.forward(),
            right: camera.right(),
            up: camera.up(),
            sun,
            day: sun.extend(0.0),
            cascades: frame::cascades(&camera, 1.0, sun, (1.0, 100.0), None, 1.0),
            ..bytemuck::Zeroable::zeroed()
        };
        let buffer = |usage, size| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let frame = buffer(wgpu::BufferUsages::UNIFORM, size_of_val(&uniforms) as u64);
        gpu.queue
            .write_buffer(&frame, 0, bytemuck::bytes_of(&uniforms));
        let smooth = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut sky = Sky::new(&gpu, &frame, &smooth);
        let weather = Weather { time: 0.0, sun, clouds: 0.0, sky_engine: false, size: 0.0 };
        let copy = buffer(wgpu::BufferUsages::MAP_READ, LIGHT_BYTES);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        sky.update(&mut encoder.begin_compute_pass(&Default::default()), weather);
        encoder.copy_buffer_to_buffer(&sky.light, 0, &copy, 0, LIGHT_BYTES);
        encoder.map_buffer_on_submit(&copy, wgpu::MapMode::Read, .., |result| result.unwrap());
        gpu.queue.submit([encoder.finish()]);
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let light: Vec<f32> = bytemuck::pod_collect_to_vec(&copy.get_mapped_range(..).unwrap());
        let colour = |index: usize| Vec3::from_slice(&light[index * 4..]);
        // The harmonics for a surface that faces up, as in `skylight`.
        let sky = colour(2) * 0.282095 + colour(3) * 0.488603
            - colour(8) * 0.315392
            - colour(10) * 0.546274;
        (colour(0), sky)
    }

    /// Measured on clear days, the sky gives level ground roughly a tenth to a
    /// sixth of what the sun gives a surface that faces it.
    #[test]
    fn sun_and_sky_balance_as_outdoors() {
        for elevation in [25.0, 45.0, 70.0] {
            let (sun, sky) = daylight(elevation);
            let share = sky.element_sum() / sun.element_sum();
            assert!(
                (0.08..0.22).contains(&share),
                "at {elevation} degrees: {share}"
            );
            assert!(sky.z > 1.5 * sky.x, "skylight is blue: {sky}");
            assert!(sun.x > sun.z, "sunlight is warm: {sun}");
        }
    }
}
