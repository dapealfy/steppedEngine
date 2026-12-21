//! Draws the terrain as patches that get finer towards the camera. See ground.wgsl.

use std::ops::Range;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec3};
use studio_core::{Gpu, HeightField, Terrain};
use wgpu::util::DeviceExt;

use crate::frame::Volume;
use crate::materials::Splat;
use crate::roads::Lists;
use crate::surfaces::Surfaces;
use crate::town::Towns;

/// Quads a side of a patch. Matches ground.wgsl. The nearest are half a metre
/// wide, four to each height sample of a large world. Finer ones show nothing
/// more, but become smaller than a pixel, and then pixels are shaded repeatedly.
const QUADS: u32 = 32;
/// How far from the camera the finest level of detail is used through a normal
/// lens, in metres. Each level reaches four times the width of its patches.
const FINEST_REACH: f32 = 4.0 * HeightField::TILE;

/// The same for any lens. A long one magnifies what is far away, so it needs
/// more detail there. `half_height` is the tangent of half its angle.
pub fn finest_reach(half_height: f32) -> f32 {
    const NORMAL: f32 = 0.414;
    FINEST_REACH * (NORMAL / half_height).max(1.0)
}
const QUARTER: u32 = 1 << 18;

/// Matches `Patch` in ground.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Patch {
    origin: Vec2,
    quad: f32,
    bits: u32,
}

/// The patches that one view of the terrain needs.
#[derive(Default)]
pub struct Selection {
    whole: Vec<Patch>,
    quarters: Vec<Patch>,
    walls: Vec<Patch>,
    /// Boxes around the patches, as their centre and half their size.
    boxes: Vec<(Vec3, Vec3)>,
}

impl Selection {
    /// Levels of detail follow the distance from `eye`. That is the camera even
    /// for shadow maps, so that shadows fit the ground they fall on.
    pub fn new(field: &HeightField, eye: Vec3, reach: f32, volume: &Volume) -> Self {
        let mut selection = Self::default();
        let search = Search {
            field,
            eye,
            reach,
            volume,
        };
        selection.visit(&search, field.coarsest(), 0, 0);
        selection
    }

    /// The nearest and furthest distance ahead of the camera.
    pub fn depths(&self, eye: Vec3, forward: Vec3) -> (f32, f32) {
        self.boxes
            .iter()
            .fold((f32::MAX, 0.0), |(near, far), &(centre, half)| {
                let ahead = (centre - eye).dot(forward);
                let reach = half.dot(forward.abs());
                (near.min(ahead - reach), far.max(ahead + reach))
            })
    }

    fn visit(&mut self, search: &Search<'_>, level: usize, x: usize, z: usize) {
        let (low, high) = search.tile(level, x, z);
        if !search.volume.touches(low, high) {
            return;
        }
        if level == 0 || !search.within_reach(level - 1, low, high) {
            return self.add(search, level, (low, high), false);
        }
        for (x, z) in [(x * 2, z * 2), (x * 2 + 1, z * 2)]
            .into_iter()
            .flat_map(|(x, z)| [(x, z), (x, z + 1)])
        {
            let (low, high) = search.tile(level - 1, x, z);
            if search.within_reach(level - 1, low, high) {
                self.visit(search, level - 1, x, z);
            } else if search.volume.touches(low, high) {
                // Beyond the finer level's reach, so this quarter stays as coarse as its parent.
                self.add(search, level, (low, high), true);
            }
        }
    }

    fn add(&mut self, search: &Search<'_>, level: usize, (low, high): (Vec3, Vec3), quarter: bool) {
        let half_world = search.field.size() * 0.5;
        let count = if quarter { QUADS / 2 } else { QUADS };
        let patch = Patch {
            origin: Vec2::new(low.x, low.z),
            quad: (high.x - low.x) / count as f32,
            bits: level as u32 | if quarter { QUARTER } else { 0 },
        };
        self.boxes.push(((low + high) * 0.5, (high - low) * 0.5));
        let sides = [
            low.z <= -half_world,
            high.z >= half_world,
            low.x <= -half_world,
            high.x >= half_world,
        ];
        for (side, _) in sides.into_iter().enumerate().filter(|(_, edge)| *edge) {
            self.walls.push(Patch {
                bits: patch.bits | (side as u32) << 16,
                ..patch
            });
        }
        if quarter {
            self.quarters.push(patch);
        } else {
            self.whole.push(patch);
        }
    }
}

struct Search<'a> {
    field: &'a HeightField,
    eye: Vec3,
    /// How far the finest level of detail reaches.
    reach: f32,
    volume: &'a Volume,
}

impl Search<'_> {
    /// The box around a tile of the heightfield.
    fn tile(&self, level: usize, x: usize, z: usize) -> (Vec3, Vec3) {
        let side = HeightField::TILE * (1 << level) as f32;
        let half_world = self.field.size() * 0.5;
        let (low, high) = self.field.bounds(level, x, z);
        let corner = vec3(
            x as f32 * side - half_world,
            low,
            z as f32 * side - half_world,
        );
        // The curve between samples can pass a little over and under them, and
        // terraces more than that.
        (
            corner - Vec3::Y * 1.5,
            corner + vec3(side, high - low + 1.5, side),
        )
    }

    fn within_reach(&self, level: usize, low: Vec3, high: Vec3) -> bool {
        let reach = self.reach * (1 << level) as f32;
        self.eye.distance(self.eye.clamp(low, high)) < reach
    }
}

/// Which instances in the patch buffer belong to a view.
#[derive(Clone)]
pub struct Batch {
    whole: Range<u32>,
    quarters: Range<u32>,
    walls: Range<u32>,
}

/// The height map, the roads, the splat maps and the lots that a group was made for.
struct Maps {
    heights: wgpu::Texture,
    roads: wgpu::Buffer,
    splat: wgpu::Texture,
    lots: wgpu::Texture,
    group: wgpu::BindGroup,
}

pub struct Ground {
    /// Layout of the terrain maps, bind group 1.
    pub layout: wgpu::BindGroupLayout,
    /// The maps of the terrain drawn last.
    maps: Option<Maps>,
    surface_sampler: wgpu::Sampler,
    surfaces: Surfaces,
    ground: wgpu::RenderPipeline,
    wall: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    indices: wgpu::Buffer,
    patches: wgpu::Buffer,
}

impl Ground {
    pub fn new(
        gpu: &Gpu,
        [frame, light, nothing, plants]: [&wgpu::BindGroupLayout; 4],
        target: wgpu::TextureFormat,
        depth: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        let device = &gpu.device;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain maps"),
            entries: &[
                texture_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, false),
                // Terraces step up and down with the slope, but not where roads and
                // houses are, so all of that decides how high the ground is.
                texture_entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                scans(3),
                scans(4),
                for_shading(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                for_shading(
                    6,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                wgpu::BindGroupLayoutEntry {
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ..list(7)
                },
                wgpu::BindGroupLayoutEntry {
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ..list(8)
                },
                list(9),
                // The sheets and the mist of waterfalls find their place with it.
                wgpu::BindGroupLayoutEntry {
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ..list(10)
                },
                for_shading(
                    11,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                for_shading(
                    12,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                // Buildings: their pictures, where their lots are, and their looks.
                scans(13),
                scans(14),
                texture_entry(15, wgpu::ShaderStages::VERTEX_FRAGMENT, true),
                for_shading(
                    16,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let source = concat!(
            include_str!("shaders/frame.wgsl"),
            include_str!("shaders/atmosphere.wgsl"),
            include_str!("shaders/clouds.wgsl"),
            include_str!("shaders/light.wgsl"),
            include_str!("shaders/noise.wgsl"),
            include_str!("../../core/src/terrain/pieces.wgsl"),
            include_str!("shaders/surfaces.wgsl"),
            include_str!("shaders/lookup.wgsl"),
            include_str!("shaders/roads.wgsl"),
            include_str!("shaders/falls.wgsl"),
            include_str!("shaders/lots.wgsl"),
            include_str!("shaders/paddies.wgsl"),
            include_str!("shaders/ground.wgsl"),
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ground"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = |vertex: &str, shaded: bool, cull_mode| {
            // The same groups as everything else in the same pass, even those that are
            // not used. With gaps, wgpu 30 mixes up the textures on Metal.
            let third = if shaded { light } else { nothing };
            let groups = [Some(frame), Some(&layout), Some(third), Some(plants)];
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(vertex),
                bind_group_layouts: &groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Patch>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x2, 1 => Float32, 2 => Uint32
                        ],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth,
                    depth_write_enabled: Some(true),
                    // The camera's depth is reversed, a shadow map's is not.
                    depth_compare: Some(if shaded {
                        wgpu::CompareFunction::Greater
                    } else {
                        wgpu::CompareFunction::Less
                    }),
                    stencil: Default::default(),
                    bias: if shaded {
                        Default::default()
                    } else {
                        wgpu::DepthBiasState {
                            constant: 1,
                            slope_scale: 1.5,
                            clamp: 0.0,
                        }
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: if shaded { samples } else { 1 },
                    ..Default::default()
                },
                fragment: shaded.then_some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("shade"),
                    compilation_options: Default::default(),
                    targets: &[Some(target.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            ground: pipeline("ground", true, Some(wgpu::Face::Back)),
            wall: pipeline("wall", true, None),
            shadow: pipeline("ground_shadow", false, None),
            indices: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("patch indices"),
                contents: bytemuck::cast_slice(&patch_indices()),
                usage: wgpu::BufferUsages::INDEX,
            }),
            patches: patch_buffer(device, 1024),
            maps: None,
            surfaces: Surfaces::plain(gpu),
            surface_sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("surface"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            }),
            layout,
        }
    }

    /// Takes the textures of the ground from the library.
    pub fn load(&mut self, gpu: &Gpu, library: &Path) -> Result<(), String> {
        let path = library.join(studio_assets::ground::FILE);
        self.surfaces = Surfaces::load(gpu, &path)?;
        self.maps = None;
        Ok(())
    }

    /// Chooses the terrain that the next draws show, with its roads, what its
    /// ground is made of, and its towns.
    pub fn show(
        &mut self,
        gpu: &Gpu,
        terrain: &Terrain,
        roads: &Lists,
        splat: &Splat,
        towns: &Towns,
    ) {
        let heights = terrain.height_map();
        if self.maps.as_ref().is_some_and(|it| {
            it.heights == *heights
                && it.roads == roads.pieces
                && it.splat == *splat.maps()
                && it.lots == towns.map
        }) {
            return;
        }
        let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain maps"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view(heights)),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(terrain.surface_map())),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.surface_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.surfaces.colours),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&self.surfaces.normals),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.surfaces.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: self.surfaces.materials.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: roads.pieces.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: roads.tiles.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: roads.marks.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: roads.falls.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&splat.maps().create_view(
                        &wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            ..Default::default()
                        },
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: splat.looks().as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: wgpu::BindingResource::TextureView(&towns.skins.colours),
                },
                wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::TextureView(&towns.skins.normals),
                },
                wgpu::BindGroupEntry {
                    binding: 15,
                    resource: wgpu::BindingResource::TextureView(&view(&towns.map)),
                },
                wgpu::BindGroupEntry {
                    binding: 16,
                    resource: towns.skins.table.as_entire_binding(),
                },
            ],
        });
        self.maps = Some(Maps {
            heights: heights.clone(),
            roads: roads.pieces.clone(),
            splat: splat.maps().clone(),
            lots: towns.map.clone(),
            group,
        });
    }

    /// Uploads the patches of several views. Each view but the first is drawn
    /// into the shadow cascade that follows from its position.
    pub fn upload(&mut self, gpu: &Gpu, views: &[&Selection]) -> Vec<Batch> {
        let mut patches: Vec<Patch> = Vec::new();
        let batches = views
            .iter()
            .enumerate()
            .map(|(index, view)| {
                let cascade = (index.saturating_sub(1) as u32) << 8;
                let mut append = |part: &[Patch]| {
                    let start = patches.len() as u32;
                    patches.extend(part.iter().map(|patch| Patch {
                        bits: patch.bits | cascade,
                        ..*patch
                    }));
                    start..patches.len() as u32
                };
                Batch {
                    whole: append(&view.whole),
                    quarters: append(&view.quarters),
                    walls: append(&view.walls),
                }
            })
            .collect();
        let bytes: &[u8] = bytemuck::cast_slice(&patches);
        if bytes.len() as u64 > self.patches.size() {
            self.patches = patch_buffer(&gpu.device, patches.len().next_power_of_two());
        }
        gpu.queue.write_buffer(&self.patches, 0, bytes);
        batches
    }

    /// Draws the terrain and the walls around it. Expects the frame and the
    /// light to be bound, and leaves the maps of the ground bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, batch: &Batch) {
        pass.set_pipeline(&self.ground);
        self.draw_patches(pass, batch);
        pass.set_pipeline(&self.wall);
        pass.draw(0..QUADS * 6, batch.walls.clone());
    }

    /// Draws the terrain into a shadow map. Expects the other groups to be bound.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, batch: &Batch) {
        pass.set_pipeline(&self.shadow);
        self.draw_patches(pass, batch);
    }

    fn draw_patches(&self, pass: &mut wgpu::RenderPass<'_>, batch: &Batch) {
        let maps = self.maps.as_ref().map(|it| &it.group);
        pass.set_bind_group(1, maps, &[]);
        pass.set_vertex_buffer(0, self.patches.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        let all = QUADS * QUADS * 6;
        pass.draw_indexed(0..all, 0, batch.whole.clone());
        pass.draw_indexed(0..all / 4, 0, batch.quarters.clone());
    }
}

fn patch_buffer(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("patches"),
        size: (count * size_of::<Patch>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Two triangles for every quad, counter-clockwise from above. The north-west
/// quarter comes first, so that it can be drawn alone. Quads go in narrow
/// columns, because the GPU only remembers the last few corners it has placed.
fn patch_indices() -> Vec<u16> {
    let mut quads: Vec<(u32, u32)> = (0..QUADS)
        .flat_map(|z| (0..QUADS).map(move |x| (x, z)))
        .collect();
    quads.sort_by_key(|&(x, z)| (x.max(z) >= QUADS / 2, x / 8, z, x));
    quads
        .into_iter()
        .flat_map(|(x, z)| {
            let at = |x: u32, z: u32| (z * (QUADS + 1) + x) as u16;
            let (nw, ne, sw, se) = (at(x, z), at(x + 1, z), at(x, z + 1), at(x + 1, z + 1));
            [nw, sw, ne, ne, sw, se]
        })
        .collect()
}

fn for_shading(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

/// A stack of textures with one layer for every scan.
/// Numbers that the shading looks up.
fn list(binding: u32) -> wgpu::BindGroupLayoutEntry {
    for_shading(
        binding,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

fn scans(binding: u32) -> wgpu::BindGroupLayoutEntry {
    for_shading(
        binding,
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
    )
}

pub fn texture_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    filterable: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const SIZE: f32 = 2048.0;

    fn rolling_ground() -> HeightField {
        let resolution = 2049;
        let heights = (0..resolution * resolution)
            .map(|i| {
                let (x, z) = ((i % resolution) as f32, (i / resolution) as f32);
                let hills = 120.0 * (x * 0.011).sin() * (z * 0.007).cos();
                let bumps = 9.0 * (x * 0.13 + z * 0.09).sin();
                // A cliff, where patches are much taller than they are wide.
                let cliff = if x + 0.3 * z > 900.0 { 90.0 } else { 0.0 };
                hills + bumps + cliff
            })
            .collect();
        HeightField::new(SIZE, resolution, heights)
    }

    /// Where a grid point ends up: the same sums as `place` in ground.wgsl.
    fn place(field: &HeightField, eye: Vec3, patch: &Patch, cell: Vec2) -> Vec2 {
        let mut p = patch.origin + cell * patch.quad;
        let mut quad = patch.quad;
        let mut reach = FINEST_REACH * (1 << (patch.bits & 255)) as f32;
        for _ in 0..2 {
            let nearest = ((p + SIZE * 0.5) / field.spacing() + 0.5).floor() * field.spacing();
            let ground = field.height(nearest.x - SIZE * 0.5, nearest.y - SIZE * 0.5);
            let distance = vec3(p.x, ground, p.y).distance(eye);
            let slide = ((distance / reach - 0.7) / 0.3).clamp(0.0, 1.0);
            let index = ((p + SIZE * 0.5) / quad).round();
            p -= (index - 2.0 * (index * 0.5).floor()) * slide * quad;
            if slide < 1.0 {
                break;
            }
            quad *= 2.0;
            reach *= 2.0;
        }
        p
    }

    fn views() -> Vec<Vec3> {
        vec![
            vec3(3.7, 60.0, -12.2),
            vec3(-811.3, 140.0, 702.9),
            vec3(1023.0, 30.0, 1023.0),
            vec3(700.0, 900.0, 1900.0),
            vec3(0.0, 5000.0, 0.0),
        ]
    }

    /// A mesh without cracks crosses every inner edge as often one way as the
    /// other, however its triangles fold. Only the outline of the world is left.
    #[test]
    fn the_mesh_has_no_cracks() {
        let field = rolling_ground();
        let indices = patch_indices();
        for eye in views() {
            let selection = Selection::new(&field, eye, FINEST_REACH, &Volume::everything());
            let mut crossings: HashMap<[[u32; 2]; 2], i32> = HashMap::new();
            let mut area = 0.0_f64;
            let whole = selection.whole.iter().map(|patch| (patch, &indices[..]));
            let quarter = &indices[..indices.len() / 4];
            let quarters = selection.quarters.iter().map(|patch| (patch, quarter));
            for (patch, indices) in whole.chain(quarters) {
                let points: Vec<Vec2> = (0..(QUADS + 1).pow(2))
                    .map(|i| {
                        let cell = Vec2::new((i % (QUADS + 1)) as f32, (i / (QUADS + 1)) as f32);
                        place(&field, eye, patch, cell)
                    })
                    .collect();
                for triangle in indices.chunks(3) {
                    let corners = [0, 1, 2].map(|i| points[triangle[i] as usize]);
                    let [a, b, c] = corners;
                    area -= 0.5 * f64::from((b - a).perp_dot(c - a));
                    // Corners that meet come from the same sums, so they match exactly.
                    let keys = corners.map(|p| [p.x + 0.0, p.y + 0.0].map(f32::to_bits));
                    for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                        if keys[from] < keys[to] {
                            *crossings.entry([keys[from], keys[to]]).or_default() += 1;
                        } else if keys[from] > keys[to] {
                            *crossings.entry([keys[to], keys[from]]).or_default() -= 1;
                        }
                    }
                }
            }
            assert!(
                (area / f64::from(SIZE * SIZE) - 1.0).abs() < 1e-6,
                "{eye}: {area}"
            );
            for (edge, crossings) in crossings {
                let edge = edge.map(|point| point.map(f32::from_bits));
                let on_outline =
                    (0..2).any(|axis| edge.iter().all(|point| point[axis].abs() == SIZE * 0.5));
                let expected = i32::from(on_outline);
                assert_eq!(crossings.abs(), expected, "seen from {eye}, at {edge:?}");
            }
        }
    }

    #[test]
    fn detail_is_fine_up_close_and_stays_affordable() {
        let field = rolling_ground();
        for eye in views() {
            let selection = Selection::new(&field, eye, FINEST_REACH, &Volume::everything());
            let triangles = (selection.whole.len() as u32 * 4 + selection.quarters.len() as u32)
                * QUADS.pow(2)
                / 2;
            assert!(triangles < 4_000_000, "{triangles} from {eye}");
        }
        let eye = vec3(3.7, field.height(3.7, -12.2) + 2.0, -12.2);
        let selection = Selection::new(&field, eye, FINEST_REACH, &Volume::everything());
        let under = selection.whole.iter().find(|patch| {
            let offset = Vec2::new(eye.x, eye.z) - patch.origin;
            offset.min_element() >= 0.0 && offset.max_element() < patch.quad * QUADS as f32
        });
        assert_eq!(under.unwrap().quad, 0.5);
    }

    #[test]
    fn walls_surround_the_world() {
        let field = rolling_ground();
        for eye in views() {
            let selection = Selection::new(&field, eye, FINEST_REACH, &Volume::everything());
            let mut lengths = [0.0; 4];
            for wall in &selection.walls {
                let count = if wall.bits & QUARTER != 0 {
                    QUADS / 2
                } else {
                    QUADS
                };
                lengths[(wall.bits >> 16 & 3) as usize] += wall.quad * count as f32;
            }
            assert_eq!(lengths, [SIZE; 4]);
        }
    }
}
