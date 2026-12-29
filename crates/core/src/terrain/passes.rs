//! The compute pipelines that build terrain, and what they read.

use bytemuck::{Pod, Zeroable};

use crate::{Gpu, Layer, Terrain};

/// What shaders need to know about roads, to be put in front of them.
pub const PIECES: &str = include_str!("pieces.wgsl");

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pass {
    LevelGround,
    Noise,
    Shape,
    Terraces,
    Ravines,
    Cliffs,
    /// Takes away what is too thin to stand. Comes after `Cliffs`.
    Wear,
    SmoothAcross,
    SmoothDown,
    Sculpt,
    Picture,
    /// Applies an erosion that was worked out beforehand.
    Erode,
    /// Comes after all layers.
    Roads,
}

/// Matches `Layer` in layers.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Parameters {
    pub style: u32,
    pub blend: u32,
    pub seed: u32,
    pub rules: u32,
    pub strength: f32,
    pub spacing: f32,
    pub corner: f32,
    pub map_step: u32,
    pub origin: [u32; 2],
    pub extent: [u32; 2],
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub mask: [Rule; Layer::MAX_RULES],
}

/// Matches `Rule` in layers.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Rule {
    pub by: u32,
    pub invert: u32,
    pub low: f32,
    pub high: f32,
    pub fade: f32,
    pub size: f32,
    pub _pad: [f32; 2],
}

/// Matches `Part` in surface.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Part {
    pub spacing: f32,
    pub _pad: u32,
    pub origin: [u32; 2],
}

pub struct Passes {
    layer_layout: wgpu::BindGroupLayout,
    eroded_layout: wgpu::BindGroupLayout,
    road_layout: wgpu::BindGroupLayout,
    surface_layout: wgpu::BindGroupLayout,
    level_ground: wgpu::ComputePipeline,
    noise: wgpu::ComputePipeline,
    shape: wgpu::ComputePipeline,
    terraces: wgpu::ComputePipeline,
    ravines: wgpu::ComputePipeline,
    cliffs: wgpu::ComputePipeline,
    wear: wgpu::ComputePipeline,
    smooth_across: wgpu::ComputePipeline,
    smooth_down: wgpu::ComputePipeline,
    sculpt: wgpu::ComputePipeline,
    picture: wgpu::ComputePipeline,
    roads: wgpu::ComputePipeline,
    apply_erosion: wgpu::ComputePipeline,
    pub erosion_mask: wgpu::ComputePipeline,
    pub measure: wgpu::ComputePipeline,
    pub shrink: wgpu::ComputePipeline,
}

/// What a layer's pass reads besides its parameters, and where it writes.
pub struct LayerViews<'a> {
    pub below: &'a wgpu::TextureView,
    pub halfway: &'a wgpu::TextureView,
    pub result: &'a wgpu::TextureView,
    pub pages: &'a wgpu::TextureView,
    pub own_map: &'a wgpu::TextureView,
    pub painted_mask: &'a wgpu::TextureView,
    pub picture: &'a wgpu::TextureView,
}

impl Passes {
    pub fn new(device: &wgpu::Device) -> Self {
        use wgpu::TextureSampleType::{Float, Uint};
        use wgpu::TextureViewDimension::{D2, D2Array};
        let numbers = Float { filterable: false };
        let layer_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("layer"),
            entries: &[
                uniform(0, size_of::<Parameters>()),
                texture(1, numbers, D2),
                texture(2, numbers, D2),
                storage(3, Terrain::HEIGHT_FORMAT),
                texture(4, numbers, D2Array),
                texture(5, Uint, D2),
                texture(6, Uint, D2),
                texture(7, Uint, D2),
            ],
        });
        let eroded_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("eroded"),
            entries: &[
                texture(0, numbers, D2),
                storage(1, wgpu::TextureFormat::R32Float),
            ],
        });
        let road_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("roads"),
            entries: &[
                uniform(0, size_of::<Parameters>()),
                texture(1, numbers, D2),
                storage(2, Terrain::HEIGHT_FORMAT),
                list(3),
                list(4),
                list(5),
            ],
        });
        let surface_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("surface"),
            entries: &[
                texture(0, numbers, D2),
                storage(1, Terrain::SURFACE_FORMAT),
                uniform(2, size_of::<Part>()),
            ],
        });
        let source = concat!(
            include_str!("noise.wgsl"),
            include_str!("layers.wgsl"),
            include_str!("ravines.wgsl"),
            include_str!("cliffs.wgsl"),
        );
        let layers = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("layers"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let roads = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("roads"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(include_str!("pieces.wgsl"), include_str!("roads.wgsl")).into(),
            ),
        });
        let surface = device.create_shader_module(wgpu::include_wgsl!("surface.wgsl"));
        let pipeline = |module, layouts: &[Option<&wgpu::BindGroupLayout>], entry| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: layouts,
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let layer = [Some(&layer_layout)];
        let eroded = [Some(&layer_layout), Some(&eroded_layout)];
        Self {
            level_ground: pipeline(&layers, &layer, "level_ground"),
            noise: pipeline(&layers, &layer, "noise"),
            shape: pipeline(&layers, &layer, "shape"),
            terraces: pipeline(&layers, &layer, "terraces"),
            ravines: pipeline(&layers, &layer, "ravines"),
            cliffs: pipeline(&layers, &layer, "cliffs"),
            wear: pipeline(&layers, &layer, "wear"),
            smooth_across: pipeline(&layers, &layer, "smooth_across"),
            smooth_down: pipeline(&layers, &layer, "smooth_down"),
            sculpt: pipeline(&layers, &layer, "sculpt"),
            picture: pipeline(&layers, &layer, "picture"),
            apply_erosion: pipeline(&layers, &eroded, "apply_erosion"),
            erosion_mask: pipeline(&layers, &eroded, "erosion_mask"),
            roads: pipeline(&roads, &[Some(&road_layout)], "lay_roads"),
            measure: pipeline(&surface, &[Some(&surface_layout)], "measure"),
            shrink: pipeline(&surface, &[Some(&surface_layout)], "shrink"),
            layer_layout,
            eroded_layout,
            road_layout,
            surface_layout,
        }
    }

    pub fn pipeline(&self, pass: Pass) -> &wgpu::ComputePipeline {
        match pass {
            Pass::LevelGround => &self.level_ground,
            Pass::Noise => &self.noise,
            Pass::Shape => &self.shape,
            Pass::Terraces => &self.terraces,
            Pass::Ravines => &self.ravines,
            Pass::Cliffs => &self.cliffs,
            Pass::Wear => &self.wear,
            Pass::SmoothAcross => &self.smooth_across,
            Pass::SmoothDown => &self.smooth_down,
            Pass::Sculpt => &self.sculpt,
            Pass::Picture => &self.picture,
            Pass::Erode => &self.apply_erosion,
            Pass::Roads => &self.roads,
        }
    }

    /// What applying an erosion reads besides a layer's group: the erosion,
    /// and where to note how much of it applies.
    pub fn eroded_group(
        &self,
        gpu: &Gpu,
        eroded: &wgpu::TextureView,
        applied: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("eroded"),
            layout: &self.eroded_layout,
            entries: &[view(0, eroded), view(1, applied)],
        })
    }

    pub fn layer_group(
        &self,
        gpu: &Gpu,
        parameters: &wgpu::Buffer,
        views: &LayerViews<'_>,
    ) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("layer"),
            layout: &self.layer_layout,
            entries: &[
                slot(0, parameters, size_of::<Parameters>()),
                view(1, views.below),
                view(2, views.halfway),
                view(3, views.result),
                view(4, views.pages),
                view(5, views.own_map),
                view(6, views.painted_mask),
                view(7, views.picture),
            ],
        })
    }

    pub fn road_group(
        &self,
        gpu: &Gpu,
        parameters: &wgpu::Buffer,
        [below, result]: [&wgpu::TextureView; 2],
        [pieces, tiles, falls]: [&wgpu::Buffer; 3],
    ) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("roads"),
            layout: &self.road_layout,
            entries: &[
                slot(0, parameters, size_of::<Parameters>()),
                view(1, below),
                view(2, result),
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: pieces.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: tiles.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: falls.as_entire_binding(),
                },
            ],
        })
    }

    /// The passes that fill the surface map: the first measures the heights,
    /// each of the others halves the mip level before it.
    pub fn surface_groups(
        &self,
        gpu: &Gpu,
        heights: &wgpu::TextureView,
        surface: &wgpu::Texture,
        parts: &wgpu::Buffer,
    ) -> Vec<wgpu::BindGroup> {
        let level = |level| {
            surface.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        (0..surface.mip_level_count())
            .map(|mip| {
                let larger = (mip > 0).then(|| level(mip - 1));
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("surface"),
                    layout: &self.surface_layout,
                    entries: &[
                        view(0, larger.as_ref().unwrap_or(heights)),
                        view(1, &level(mip)),
                        slot(2, parts, size_of::<Part>()),
                    ],
                })
            })
            .collect()
    }
}

fn layout_entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    }
}

fn uniform(binding: u32, size: usize) -> wgpu::BindGroupLayoutEntry {
    layout_uniform(binding, size, true)
}

pub(super) fn layout_uniform(binding: u32, size: usize, dynamic: bool) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: dynamic,
        min_binding_size: wgpu::BufferSize::new(size as u64),
    };
    layout_entry(binding, ty)
}

/// A flat texture.
pub(super) fn layout_texture(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
) -> wgpu::BindGroupLayoutEntry {
    texture(binding, sample_type, wgpu::TextureViewDimension::D2)
}

pub(super) fn layout_storage(binding: u32, format: wgpu::TextureFormat) -> wgpu::BindGroupLayoutEntry {
    storage(binding, format)
}

fn texture(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    layout_entry(binding, ty)
}

fn storage(binding: u32, format: wgpu::TextureFormat) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    layout_entry(binding, ty)
}

/// Numbers that a shader can look up, as many as there are.
fn list(binding: u32) -> wgpu::BindGroupLayoutEntry {
    let ty = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only: true },
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    layout_entry(binding, ty)
}

fn view(binding: u32, view: &wgpu::TextureView) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    }
}

/// One of many structs in a buffer, chosen by a dynamic offset.
pub(super) fn slot(binding: u32, buffer: &wgpu::Buffer, size: usize) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset: 0,
            size: wgpu::BufferSize::new(size as u64),
        }),
    }
}
