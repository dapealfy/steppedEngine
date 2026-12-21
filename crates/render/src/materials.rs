//! What the ground is made of, baked from the scene's materials into splat
//! maps: each texel holds how much of each material lies there. The ground is
//! drawn with them, and Unity's terrain gets them. See splat.wgsl.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use studio_core::{Atlas, Gpu, Material, Raster, read_layer};

use crate::World;

/// Materials a scene can have, and so the channels of the two splat maps.
pub const SLOTS: usize = 8;
/// Heights for each texel of the splat maps, along each side.
const SPARSER: u32 = 2;
const MIPS: u32 = 7;
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Matches `Rule` in splat.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Rule {
    by: u32,
    invert: u32,
    low: f32,
    high: f32,
    fade: f32,
    size: f32,
    _pad: [f32; 2],
}

/// Matches `Slot` in splat.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Slot {
    shown: u32,
    coverage: f32,
    rules: u32,
    painted: u32,
    seed: u32,
    _pad: [u32; 3],
    mask: [Rule; Material::MAX_RULES],
}

/// Matches `Stack` in splat.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Stack {
    count: u32,
    side: u32,
    half_size: f32,
    sea: f32,
    map_step: u32,
    map_tiles: u32,
    slope_level: u32,
    _pad: u32,
    slots: [Slot; SLOTS],
}

/// What the splat maps were baked from.
struct Known {
    heights: wgpu::Texture,
    revision: u64,
    materials: Vec<Material>,
    sea: Option<f32>,
    cover: u64,
}

pub struct Splat {
    layout: wgpu::BindGroupLayout,
    halve_layout: wgpu::BindGroupLayout,
    bake: wgpu::ComputePipeline,
    halve: wgpu::ComputePipeline,
    sampler: wgpu::Sampler,
    stack: wgpu::Buffer,
    places: wgpu::Buffer,
    atlas: Atlas,
    /// Two layers of four materials each, with mip levels.
    maps: wgpu::Texture,
    /// Which look each material shows, for the ground: `array<vec4u, 2>`.
    looks: wgpu::Buffer,
    known: Option<Known>,
    /// Goes up whenever the maps are baked.
    generation: u64,
}

impl Splat {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let float = |filterable| wgpu::TextureSampleType::Float { filterable };
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let texture = |binding, sample_type, view_dimension| {
            entry(
                binding,
                wgpu::BindingType::Texture {
                    sample_type,
                    view_dimension,
                    multisampled: false,
                },
            )
        };
        let storage = |binding| {
            entry(
                binding,
                wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                },
            )
        };
        use wgpu::TextureViewDimension::{D2, D2Array};
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("splat"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                texture(1, float(false), D2),
                texture(2, float(true), D2),
                texture(3, float(true), D2),
                entry(
                    4,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                texture(5, float(true), D2),
                texture(6, float(false), D2Array),
                entry(
                    7,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                storage(8),
            ],
        });
        let halve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("halve splat"),
            entries: &[texture(9, float(false), D2Array), storage(10)],
        });
        let source = concat!(
            include_str!("../../core/src/terrain/noise.wgsl"),
            include_str!("shaders/splat.wgsl"),
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("splat"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = |layout: &wgpu::BindGroupLayout, entry| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            bake: pipeline(&layout, "bake"),
            halve: pipeline(&halve_layout, "halve"),
            layout,
            halve_layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("splat"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            stack: buffer(
                "materials",
                size_of::<Stack>() as u64,
                wgpu::BufferUsages::UNIFORM,
            ),
            places: buffer("painted materials", 256, wgpu::BufferUsages::STORAGE),
            atlas: Atlas::new(gpu),
            maps: maps(device, 1),
            looks: buffer("looks of materials", 32, wgpu::BufferUsages::UNIFORM),
            known: None,
            generation: 0,
        }
    }

    /// A number that goes up whenever the maps are baked again.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The splat maps: two layers of four materials each, from the bottom of
    /// the scene's materials up, with mip levels.
    pub fn maps(&self) -> &wgpu::Texture {
        &self.maps
    }

    /// Which look each of the materials shows, as `array<vec4u, 2>`.
    pub fn looks(&self) -> &wgpu::Buffer {
        &self.looks
    }

    /// Bakes the maps again if anything they follow has changed: the ground,
    /// the materials, the sea, or where trees stand. Returns whether it did.
    pub fn follow(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        world: &World<'_>,
        (cover, covered): (&wgpu::Texture, u64),
    ) -> bool {
        let scene = world.scene;
        let heights = world.terrain.height_map();
        let same = self.known.as_ref().is_some_and(|known| {
            known.heights == *heights
                && known.revision == world.revision
                && known.sea == scene.sea
                && known.cover == covered
                && same_materials(&known.materials, &scene.materials)
        });
        if same {
            return false;
        }
        let side = (heights.width() - 1) / SPARSER + 1;
        if self.maps.width() != side {
            self.maps = maps(&gpu.device, side);
        }

        // Paint maps of the materials that are shown.
        let materials = &scene.materials[..scene.materials.len().min(SLOTS)];
        let painted: Vec<&Raster> = materials
            .iter()
            .filter(|it| it.visible && it.paint.painted().is_some())
            .map(|it| it.paint.as_ref())
            .collect();
        self.atlas.hold(gpu, &painted);
        let mut places: Vec<u32> = Vec::new();
        let mut stack = Stack {
            count: materials.len() as u32,
            side,
            half_size: 0.5 * scene.size,
            sea: scene.sea.unwrap_or(0.0),
            map_step: 1,
            map_tiles: 1,
            slope_level: (8.0 / world.terrain.spacing()).log2().round().max(0.0) as u32,
            _pad: 0,
            slots: Default::default(),
        };
        let mut looks = [0_u32; SLOTS];
        for (index, material) in materials.iter().enumerate() {
            looks[index] = material.look as u32;
            let paint = &material.paint;
            let painted = if material.visible && paint.painted().is_some() {
                let first = places.len() as u32;
                places.extend(self.atlas.places(paint));
                // Paint is as fine as the full terrain, so drafts skip some of it.
                stack.map_step = ((paint.side() - 1) / (side as usize - 1)).max(1) as u32;
                stack.map_tiles = paint.tiles_across() as u32;
                first
            } else {
                u32::MAX
            };
            let mut mask = [Rule::default(); Material::MAX_RULES];
            for (slot, rule) in mask.iter_mut().zip(&material.rules) {
                *slot = Rule {
                    by: rule.by as u32,
                    invert: rule.invert.into(),
                    low: rule.from,
                    high: rule.to,
                    fade: rule.fade,
                    size: rule.size,
                    _pad: [0.0; 2],
                };
            }
            stack.slots[index] = Slot {
                shown: material.visible.into(),
                coverage: material.coverage,
                rules: material.rules.len().min(Material::MAX_RULES) as u32,
                painted,
                seed: material.id.0,
                _pad: [0; 3],
                mask,
            };
        }
        gpu.queue
            .write_buffer(&self.stack, 0, bytemuck::bytes_of(&stack));
        gpu.queue
            .write_buffer(&self.looks, 0, bytemuck::cast_slice(&looks));
        if places.is_empty() {
            places.push(0);
        }
        let bytes: &[u8] = bytemuck::cast_slice(&places);
        if bytes.len() as u64 > self.places.size() {
            self.places = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("painted materials"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        gpu.queue.write_buffer(&self.places, 0, bytes);

        let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        let level = |level: u32| {
            self.maps.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("splat"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.stack.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(heights)),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view(world.terrain.surface_map())),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&view(world.terrain.erosion_maps())),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&view(cover)),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&self.atlas.view()),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: self.places.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&level(0)),
                },
            ],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("bake materials"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.bake);
        pass.set_bind_group(0, &group, &[]);
        let groups = side.div_ceil(8);
        pass.dispatch_workgroups(groups, groups, 1);
        pass.set_pipeline(&self.halve);
        for mip in 1..self.maps.mip_level_count() {
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("halve splat"),
                layout: &self.halve_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 9,
                        resource: wgpu::BindingResource::TextureView(&level(mip - 1)),
                    },
                    wgpu::BindGroupEntry {
                        binding: 10,
                        resource: wgpu::BindingResource::TextureView(&level(mip)),
                    },
                ],
            });
            pass.set_bind_group(0, &group, &[]);
            let groups = (side >> mip).max(1).div_ceil(8);
            pass.dispatch_workgroups(groups, groups, 1);
        }
        drop(pass);
        self.known = Some(Known {
            heights: heights.clone(),
            revision: world.revision,
            materials: scene.materials.clone(),
            sea: scene.sea,
            cover: covered,
        });
        self.generation += 1;
        true
    }

    /// The finest level of the maps, as the processor sees it: texels along
    /// each side, and for each texel the shares of all eight materials from 0
    /// to 255.
    pub fn read(&self, gpu: &Gpu) -> (u32, Vec<[u8; SLOTS]>) {
        let side = self.maps.width();
        let layers: Vec<Vec<u8>> = (0..2)
            .map(|layer| read_layer(gpu, &self.maps, layer))
            .collect();
        let texels = (0..(side * side) as usize)
            .map(|index| {
                let mut shares = [0; SLOTS];
                shares[..4].copy_from_slice(&layers[0][index * 4..index * 4 + 4]);
                shares[4..].copy_from_slice(&layers[1][index * 4..index * 4 + 4]);
                shares
            })
            .collect();
        (side, texels)
    }
}

/// Whether two lists of materials are the same, with paint compared by the
/// map it is, so that a painted tile is not compared texel by texel.
fn same_materials(a: &[Material], b: &[Material]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            Arc::ptr_eq(&a.paint, &b.paint)
                && Material {
                    paint: Arc::clone(&b.paint),
                    ..a.clone()
                } == *b
        })
}

fn maps(device: &wgpu::Device, side: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("splat maps"),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 2,
        },
        mip_level_count: MIPS.min(side.ilog2() + 1),
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
