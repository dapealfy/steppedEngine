//! What reflections are traced with, and the ways of light below water: the closest solid
//! things on the screen, in squares that get larger and larger, and the picture itself,
//! softer and softer. See nearest.wgsl.

use glam::UVec2;
use studio_core::Gpu;

/// The largest squares are so many times wider than the smallest. Matches
/// `traced` in water_engine.wgsl.
const LEVELS: u32 = 6;
/// How many times the picture gets softer. Each time it has a quarter of the pixels.
const SOFTER: u32 = 7;

pub struct Nearest {
    gather: wgpu::ComputePipeline,
    widen: wgpu::ComputePipeline,
    soften: wgpu::ComputePipeline,
    sampler: wgpu::Sampler,
}

/// Those of one picture.
pub struct Closest {
    pub view: wgpu::TextureView,
    size: UVec2,
    groups: Vec<wgpu::BindGroup>,
    /// The picture, softer and softer.
    pub soft: wgpu::TextureView,
    softer: Vec<(UVec2, wgpu::BindGroup)>,
}

impl Nearest {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/nearest.wgsl"));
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
            widen: pipeline("widen"),
            soften: pipeline("soften"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("soft pictures"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    /// For a picture `size` pixels large, whose depth has several samples. The alpha of `bare`
    /// says how much of a pixel is ground.
    pub fn of(&self, gpu: &Gpu, [picture, bare]: [&wgpu::TextureView; 2], depth: &wgpu::TextureView, size: UVec2) -> Closest {
        let device = &gpu.device;
        let (soft, softer) = self.softer(device, picture, size);
        // Every square of a level has four of the one before it.
        let most = 1 << (LEVELS - 1);
        let size = size.map(|it| it.div_ceil(2).next_multiple_of(most));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("closest things"),
            size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg32Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let level = |level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let groups = (0..LEVELS)
            .map(|index| {
                let written = level(index);
                let finer = level(index.saturating_sub(1));
                let (pipeline, from) = if index == 0 { (&self.gather, vec![(0, depth), (6, bare)]) } else { (&self.widen, vec![(2, &finer)]) };
                let entry = |(binding, view)| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(view),
                };
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("closest things"),
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &from.into_iter().chain([(1, &written)]).map(entry).collect::<Vec<_>>(),
                })
            })
            .collect();
        Closest { view: texture.create_view(&Default::default()), size, groups, soft, softer }
    }

    fn softer(
        &self,
        device: &wgpu::Device,
        picture: &wgpu::TextureView,
        size: UVec2,
    ) -> (wgpu::TextureView, Vec<(UVec2, wgpu::BindGroup)>) {
        let half = (size / 2).max(UVec2::ONE);
        let levels = SOFTER.min(half.max_element().ilog2() + 1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("soft picture"),
            size: wgpu::Extent3d { width: half.x, height: half.y, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let views: Vec<_> = (0..levels)
            .map(|level| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: level,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        let finer = std::iter::once(picture).chain(&views);
        let groups = views.iter().zip(finer).zip(0_u32..).map(|((made, finer), level)| {
            let resources = [
                wgpu::BindingResource::TextureView(finer),
                wgpu::BindingResource::TextureView(made),
                wgpu::BindingResource::Sampler(&self.sampler),
            ];
            let entries: Vec<_> =
                resources.into_iter().zip(3..).map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource }).collect();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("soft picture"),
                layout: &self.soften.get_bind_group_layout(0),
                entries: &entries,
            });
            ((half >> level).max(UVec2::ONE), group)
        });
        (texture.create_view(&Default::default()), groups.collect())
    }

    pub fn find(&self, pass: &mut wgpu::ComputePass<'_>, closest: &Closest) {
        for (group, index) in closest.groups.iter().zip(0..) {
            pass.set_pipeline(if index == 0 { &self.gather } else { &self.widen });
            pass.set_bind_group(0, group, &[]);
            let groups = closest.size.map(|it| (it >> index).div_ceil(8));
            pass.dispatch_workgroups(groups.x, groups.y, 1);
        }
        pass.set_pipeline(&self.soften);
        for (size, group) in &closest.softer {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(size.x.div_ceil(8), size.y.div_ceil(8), 1);
        }
    }
}
