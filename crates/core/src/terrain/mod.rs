//! Builds terrain from layers on the GPU.

mod field;

use std::sync::mpsc;

use bytemuck::{Pod, Zeroable};

use crate::{Gpu, Layer, LayerKind, MaskRule, NoiseStyle, Scene, read_texture};

pub use field::HeightField;

/// Uniform buffers are read at offsets that are multiples of this.
const STRIDE: u64 = 256;
/// Level ground first, then at most two passes for each layer.
const MAX_STEPS: u64 = 1 + 2 * Scene::MAX_LAYERS as u64;

/// The maps that describe a terrain, and what it takes to build them.
pub struct Terrain {
    size: f32,
    resolution: u32,
    /// What the maps show, once nothing is left to do.
    built: Vec<Step>,
    /// Steps of a terrain under construction that have not run yet.
    to_do: std::ops::Range<usize>,
    passes: Passes,
    parameters: wgpu::Buffer,
    /// Each layer reads one of these and writes the other. The last one always
    /// writes the first.
    heights: [wgpu::Texture; 2],
    /// Between the two passes of a blur. Most terrains never need it.
    halfway: Option<wgpu::Texture>,
    surface: wgpu::Texture,
    /// For each mip level of the surface map, its pass.
    surface_groups: Vec<wgpu::BindGroup>,
    copy: wgpu::Buffer,
    copying: Option<mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>>,
    copy_is_old: bool,
}

struct Passes {
    layout: wgpu::BindGroupLayout,
    level_ground: wgpu::ComputePipeline,
    noise: wgpu::ComputePipeline,
    shape: wgpu::ComputePipeline,
    terraces: wgpu::ComputePipeline,
    smooth_across: wgpu::ComputePipeline,
    smooth_down: wgpu::ComputePipeline,
    measure: wgpu::ComputePipeline,
    shrink: wgpu::ComputePipeline,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pass {
    LevelGround,
    Noise,
    Shape,
    Terraces,
    SmoothAcross,
    SmoothDown,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    pass: Pass,
    parameters: Parameters,
}

/// Matches `Layer` in layers.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Parameters {
    style: u32,
    blend: u32,
    seed: u32,
    rules: u32,
    strength: f32,
    spacing: f32,
    corner: f32,
    _pad: f32,
    a: [f32; 4],
    b: [f32; 4],
    mask: [Rule; Layer::MAX_RULES],
}

/// Matches `Rule` in layers.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Rule {
    by: u32,
    invert: u32,
    low: f32,
    high: f32,
    fade: f32,
    size: f32,
    _pad: [f32; 2],
}

impl Terrain {
    pub const HEIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
    pub const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

    /// Maps for a square world. `resolution` is the number of samples a side,
    /// one more than a power of two.
    pub fn new(gpu: &Gpu, size: f32, resolution: u32) -> Self {
        let device = &gpu.device;
        let passes = Passes::new(device);
        let height_map = |label| {
            let usage = wgpu::TextureUsages::COPY_SRC;
            map(device, label, resolution, 1, Self::HEIGHT_FORMAT, usage)
        };
        let heights = [height_map("heights"), height_map("heights, other")];
        let surface = map(
            device,
            "surface",
            resolution,
            resolution.ilog2() + 1,
            Self::SURFACE_FORMAT,
            wgpu::TextureUsages::empty(),
        );
        let spacing = size / (resolution - 1) as f32;
        let surface_groups = passes.surface_groups(gpu, &heights[0], &surface, spacing);
        Self {
            size,
            resolution,
            built: Vec::new(),
            to_do: 0..0,
            parameters: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("layer parameters"),
                size: MAX_STEPS * STRIDE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            passes,
            heights,
            halfway: None,
            surface,
            surface_groups,
            copy: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("heights for the processor"),
                size: u64::from(padded_row(resolution)) * u64::from(resolution),
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            copying: None,
            copy_is_old: false,
        }
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    /// Metres between samples.
    pub fn spacing(&self) -> f32 {
        self.size / (self.resolution - 1) as f32
    }

    /// Whether the maps are up to date with these layers.
    pub fn shows(&self, layers: &[Layer]) -> bool {
        self.to_do.is_empty() && self.steps(layers) == self.built
    }

    /// Height in metres at every sample.
    pub fn height_map(&self) -> &wgpu::Texture {
        &self.heights[0]
    }

    /// Rise per metre to the east and to the south, curvature, and how open
    /// the sky is. It has mip levels.
    pub fn surface_map(&self) -> &wgpu::Texture {
        &self.surface
    }

    /// Brings the maps up to date with the layers. Returns false if they already were.
    pub fn build(&mut self, gpu: &Gpu, layers: &[Layer]) -> bool {
        self.build_some(gpu, layers, usize::MAX)
    }

    /// Does at most `steps` steps of [`Terrain::build`], about one for each
    /// layer. While [`Terrain::shows`] is false the maps hold nothing useful.
    /// Returns false if there was nothing to do.
    pub fn build_some(&mut self, gpu: &Gpu, layers: &[Layer], steps: usize) -> bool {
        if self.shows(layers) {
            return false;
        }
        let wanted = self.steps(layers);
        if wanted != self.built {
            self.start(gpu, wanted);
        }
        let end = self.to_do.start.saturating_add(steps).min(self.to_do.end);
        let now = self.to_do.start..end;
        self.to_do.start = end;

        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("build terrain"),
                timestamp_writes: None,
            });
            for index in now {
                self.run_step(gpu, &mut pass, index);
            }
            if self.to_do.is_empty() {
                self.measure(&mut pass);
                self.copy_is_old = true;
            }
        }
        gpu.queue.submit([encoder.finish()]);
        true
    }

    /// Prepares to build something new, whatever was under way before.
    fn start(&mut self, gpu: &Gpu, steps: Vec<Step>) {
        let mut parameters = vec![0; steps.len() * STRIDE as usize];
        for (step, slot) in steps.iter().zip(parameters.chunks_mut(STRIDE as usize)) {
            slot[..size_of::<Parameters>()].copy_from_slice(bytemuck::bytes_of(&step.parameters));
        }
        gpu.queue.write_buffer(&self.parameters, 0, &parameters);
        if self.halfway.is_none() && steps.iter().any(|step| step.pass == Pass::SmoothAcross) {
            self.halfway = Some(map(
                &gpu.device,
                "halfway through a blur",
                self.resolution,
                1,
                Self::HEIGHT_FORMAT,
                wgpu::TextureUsages::empty(),
            ));
        }
        self.to_do = 0..steps.len();
        self.built = steps;
    }

    fn run_step(&self, gpu: &Gpu, pass: &mut wgpu::ComputePass<'_>, index: usize) {
        let step = &self.built[index];
        // Counted from the end, so that the last step writes the first texture.
        let writes = |step: &&Step| step.pass != Pass::SmoothAcross;
        let target = self.built[index + 1..].iter().filter(writes).count() % 2;
        let below = &self.heights[if step.pass == Pass::SmoothAcross {
            // The other half of the blur writes next, and reads what this one reads.
            target
        } else {
            1 - target
        }];
        let halfway = self.halfway.as_ref().unwrap_or(below);
        let (halfway, result) = match step.pass {
            Pass::SmoothAcross => (below, halfway),
            Pass::SmoothDown => (halfway, &self.heights[target]),
            _ => (below, &self.heights[target]),
        };
        let group = self
            .passes
            .layer_group(gpu, &self.parameters, [below, halfway, result]);
        let groups = self.resolution.div_ceil(8);
        pass.set_pipeline(self.passes.pipeline(step.pass));
        pass.set_bind_group(0, &group, &[index as u32 * STRIDE as u32]);
        pass.dispatch_workgroups(groups, groups, 1);
    }

    /// Fills the surface map from the finished heights.
    fn measure(&self, pass: &mut wgpu::ComputePass<'_>) {
        for (level, group) in self.surface_groups.iter().enumerate() {
            let pipeline = if level == 0 {
                &self.passes.measure
            } else {
                &self.passes.shrink
            };
            let groups = (self.resolution >> level).max(1).div_ceil(8);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(groups, groups, 1);
        }
    }

    /// The heights of the latest terrain, once, as soon as they have come back
    /// from the GPU. Call it every frame.
    pub fn take_heights(&mut self, gpu: &Gpu) -> Option<HeightField> {
        // A lost device is reported by the calls that draw.
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        let arrived = match &self.copying {
            Some(copying) => Some(copying.try_recv().ok()?),
            None => None,
        };
        let mut field = None;
        if let Some(mapped) = arrived {
            self.copying = None;
            mapped.ok()?;
            field = self.copy.get_mapped_range(..).ok().map(|bytes| {
                let row = self.resolution as usize * size_of::<f32>();
                let rows = bytes.chunks(padded_row(self.resolution) as usize);
                let mut heights = Vec::with_capacity(self.resolution.pow(2) as usize);
                for line in rows {
                    heights.extend(line[..row].chunks_exact(4).map(|bytes| {
                        f32::from_le_bytes(bytes.try_into().expect("chunks of four bytes"))
                    }));
                }
                HeightField::new(self.size, self.resolution as usize, heights)
            });
            self.copy.unmap();
        }
        if self.copy_is_old {
            self.start_copy(gpu);
        }
        field
    }

    /// Whether newer heights are on their way to [`Terrain::take_heights`].
    pub fn heights_pending(&self) -> bool {
        self.copy_is_old || self.copying.is_some()
    }

    /// The heights right now. Waits for the GPU.
    pub fn heights_now(&self, gpu: &Gpu) -> HeightField {
        let bytes = read_texture(gpu, self.height_map());
        let heights = bytemuck::pod_collect_to_vec(&bytes);
        HeightField::new(self.size, self.resolution as usize, heights)
    }

    fn start_copy(&mut self, gpu: &Gpu) {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            self.heights[0].as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.copy,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row(self.resolution)),
                    rows_per_image: None,
                },
            },
            self.heights[0].size(),
        );
        let (sender, receiver) = mpsc::channel();
        encoder.map_buffer_on_submit(&self.copy, wgpu::MapMode::Read, .., move |result| {
            // The receiver is gone if the terrain was dropped meanwhile.
            let _ = sender.send(result);
        });
        gpu.queue.submit([encoder.finish()]);
        self.copying = Some(receiver);
        self.copy_is_old = false;
    }

    fn steps(&self, layers: &[Layer]) -> Vec<Step> {
        let base = Parameters {
            spacing: self.spacing(),
            corner: -0.5 * self.size,
            ..Default::default()
        };
        let mut steps = vec![Step {
            pass: Pass::LevelGround,
            parameters: base,
        }];
        for layer in layers.iter().filter(|layer| layer.visible) {
            let mut parameters = Parameters {
                blend: layer.blend as u32,
                seed: layer.seed,
                rules: layer.mask.len() as u32,
                strength: layer.strength,
                ..base
            };
            for (slot, rule) in parameters.mask.iter_mut().zip(&layer.mask) {
                *slot = Rule::new(rule);
            }
            let pass = parameters.describe(&layer.kind);
            if pass == Pass::SmoothDown {
                steps.push(Step {
                    pass: Pass::SmoothAcross,
                    parameters,
                });
            }
            steps.push(Step { pass, parameters });
        }
        steps
    }
}

impl Parameters {
    /// Fills in what is particular to a kind of layer, and says which pass draws it.
    fn describe(&mut self, kind: &LayerKind) -> Pass {
        let (style, pass, a, b) = match kind {
            LayerKind::Island(it) => (
                5,
                Pass::Shape,
                [
                    it.centre.x,
                    it.centre.y,
                    it.stretch,
                    it.direction.to_radians(),
                ],
                [it.radius, it.height, it.depth, it.ruggedness],
            ),
            LayerKind::Noise(noise) => (
                match noise.style {
                    NoiseStyle::Hills => 0,
                    NoiseStyle::Ridges => 1,
                },
                Pass::Noise,
                [
                    noise.height,
                    noise.size,
                    noise.detail,
                    // At 0.5 every octave would be as steep as the last, which looks like
                    // rubble. Real ground gets smoother towards small features.
                    0.2 + 0.4 * noise.roughness,
                ],
                [noise.weathering, noise.warp, 0.0, 0.0],
            ),
            LayerKind::Mountain(it) => (
                0,
                Pass::Shape,
                [it.centre.x, it.centre.y, 0.0, 0.0],
                [it.radius, it.height, it.steepness, it.ruggedness],
            ),
            LayerKind::Ridge(it) => (
                1,
                Pass::Shape,
                [it.start.x, it.start.y, it.end.x, it.end.y],
                [it.width, it.height, it.ruggedness, 0.0],
            ),
            LayerKind::Canyon(it) => (
                2,
                Pass::Shape,
                [it.start.x, it.start.y, it.end.x, it.end.y],
                [it.width, it.depth, it.floor, it.winding],
            ),
            LayerKind::Plateau(it) => (
                3,
                Pass::Shape,
                [it.centre.x, it.centre.y, 0.0, 0.0],
                [it.radius, it.height, it.edge, it.ruggedness],
            ),
            LayerKind::Crater(it) => (
                4,
                Pass::Shape,
                [it.centre.x, it.centre.y, 0.0, 0.0],
                [it.radius, it.depth, it.rim, it.ruggedness],
            ),
            LayerKind::Terraces(it) => (
                0,
                Pass::Terraces,
                [it.step, it.sharpness, it.unevenness, 0.0],
                [0.0; 4],
            ),
            LayerKind::Smoothing(it) => (0, Pass::SmoothDown, [it.radius, 0.0, 0.0, 0.0], [0.0; 4]),
        };
        (self.style, self.a, self.b) = (style, a, b);
        pass
    }
}

impl Rule {
    fn new(rule: &MaskRule) -> Self {
        Self {
            by: rule.by as u32,
            invert: rule.invert.into(),
            low: rule.from,
            high: rule.to,
            fade: rule.fade,
            size: rule.size,
            _pad: [0.0; 2],
        }
    }
}

impl Passes {
    fn new(device: &wgpu::Device) -> Self {
        let read = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("layer"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(size_of::<Parameters>() as u64),
                    },
                    count: None,
                },
                read(1),
                read(2),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: Terrain::HEIGHT_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });
        let shared = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("layer"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let layers = device.create_shader_module(wgpu::include_wgsl!("layers.wgsl"));
        let surface = device.create_shader_module(wgpu::include_wgsl!("surface.wgsl"));
        let pipeline = |module, layout, entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout,
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            level_ground: pipeline(&layers, Some(&shared), "level_ground"),
            noise: pipeline(&layers, Some(&shared), "noise"),
            shape: pipeline(&layers, Some(&shared), "shape"),
            terraces: pipeline(&layers, Some(&shared), "terraces"),
            smooth_across: pipeline(&layers, Some(&shared), "smooth_across"),
            smooth_down: pipeline(&layers, Some(&shared), "smooth_down"),
            measure: pipeline(&surface, None, "measure"),
            shrink: pipeline(&surface, None, "shrink"),
            layout,
        }
    }

    fn pipeline(&self, pass: Pass) -> &wgpu::ComputePipeline {
        match pass {
            Pass::LevelGround => &self.level_ground,
            Pass::Noise => &self.noise,
            Pass::Shape => &self.shape,
            Pass::Terraces => &self.terraces,
            Pass::SmoothAcross => &self.smooth_across,
            Pass::SmoothDown => &self.smooth_down,
        }
    }

    fn layer_group(
        &self,
        gpu: &Gpu,
        parameters: &wgpu::Buffer,
        textures: [&wgpu::Texture; 3],
    ) -> wgpu::BindGroup {
        let [below, halfway, result] =
            textures.map(|texture| texture.create_view(&Default::default()));
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("layer"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: parameters,
                        offset: 0,
                        size: wgpu::BufferSize::new(size_of::<Parameters>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&below),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&halfway),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&result),
                },
            ],
        })
    }

    fn surface_groups(
        &self,
        gpu: &Gpu,
        heights: &wgpu::Texture,
        surface: &wgpu::Texture,
        spacing: f32,
    ) -> Vec<wgpu::BindGroup> {
        let constants = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("spacing"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue
            .write_buffer(&constants, 0, bytemuck::bytes_of(&spacing));
        let level = |level| {
            surface.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let heights = heights.create_view(&Default::default());
        let mut groups = vec![surface_group(
            gpu,
            &self.measure,
            [&heights, &level(0)],
            Some(&constants),
        )];
        for smaller in 1..surface.mip_level_count() {
            let views = [&level(smaller - 1), &level(smaller)];
            groups.push(surface_group(gpu, &self.shrink, views, None));
        }
        groups
    }
}

fn surface_group(
    gpu: &Gpu,
    pipeline: &wgpu::ComputePipeline,
    [read, write]: [&wgpu::TextureView; 2],
    spacing: Option<&wgpu::Buffer>,
) -> wgpu::BindGroup {
    let mut entries = vec![
        wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(read),
        },
        wgpu::BindGroupEntry {
            binding: 1,
            resource: wgpu::BindingResource::TextureView(write),
        },
    ];
    entries.extend(spacing.map(|buffer| wgpu::BindGroupEntry {
        binding: 2,
        resource: buffer.as_entire_binding(),
    }));
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("surface"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    })
}

/// A square map that passes can write and everything else can read.
fn map(
    device: &wgpu::Device,
    label: &str,
    resolution: u32,
    mip_level_count: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: resolution,
            height: resolution,
            depth_or_array_layers: 1,
        },
        mip_level_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

/// Bytes a row of heights takes in a buffer, where rows start on fixed boundaries.
fn padded_row(resolution: u32) -> u32 {
    (resolution * size_of::<f32>() as u32).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}
