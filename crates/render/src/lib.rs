//! Draws a scene with wgpu. Knows nothing about windows or the interface.

mod camera;
mod frame;
mod ground;
mod plants;
mod roads;
mod sky;
mod structures;
mod surfaces;
mod timer;
mod water;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::{UVec2, Vec2, Vec4, vec4};
use studio_core::{Gpu, HeightField, Id, Network, Pool, Scene, Terrain, read_texture};

use frame::{CASCADES, FrameUniforms, SHADOW_SIZE, Volume};
use ground::{Ground, Selection, texture_entry};
use plants::{Plants, Targets};
use roads::Roads;
use sky::Sky;
use structures::Built;
use water::Water;

pub use camera::Camera;
pub use plants::{Portrait, turn};
pub use studio_assets::library::Form;
pub use timer::GpuTimer;

/// Light is added up in linear HDR and turned into display colours at the very end.
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Samples per pixel along edges. Apple's GPUs resolve these on the chip,
/// without keeping them in memory.
const SAMPLES: u32 = 4;

/// How to look at a scene.
#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    pub camera: Camera,
    pub grid: bool,
    /// Marks the ground where a brush points.
    pub brush: Option<Ring>,
    /// Leaves out the haze over distance, for maps.
    pub clear_air: bool,
    /// Seconds, for whatever moves in the wind.
    pub time: f32,
    /// Draw everything as it is now, even if that takes longer. Pictures need it,
    /// a window would rather keep moving.
    pub settled: bool,
}

/// The outline of a brush on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    /// East and south.
    pub at: Vec2,
    pub radius: f32,
    /// Where it begins to fade, counted from the middle.
    pub inner: f32,
}

/// What there is to see.
#[derive(Clone, Copy)]
pub struct World<'a> {
    pub scene: &'a Scene,
    pub terrain: &'a Terrain,
    /// A copy of the terrain's heights, which may be a frame or two old.
    pub heights: &'a HeightField,
    /// The water of the scene's lakes on this ground.
    pub pools: &'a [Pool],
    /// Where its roads run and meet.
    pub roads: &'a Arc<Network>,
    /// Another number whenever the heights have changed.
    pub revision: u64,
}

pub struct Renderer {
    output_format: wgpu::TextureFormat,
    frame: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    light_group: wgpu::BindGroup,
    sky: Sky,
    ground: Ground,
    plants: Plants,
    roads: Roads,
    built: Built,
    water: Water,
    /// Stands where the light does not belong, in shadow passes.
    nothing: wgpu::BindGroup,
    /// One view of the shadow texture for each cascade.
    shadow_maps: [wgpu::TextureView; CASCADES],
    sky_pipeline: wgpu::RenderPipeline,
    output_pipeline: wgpu::RenderPipeline,
    smooth: wgpu::Sampler,
    image: Option<Image>,
}

/// The scene at its own resolution, before it is scaled into place.
struct Image {
    size: UVec2,
    light: wgpu::TextureView,
    edges: wgpu::TextureView,
    depth: wgpu::TextureView,
    group: wgpu::BindGroup,
}

impl Renderer {
    /// `output_format` is what [`Renderer::show`] draws onto. It must not be an
    /// sRGB format, because the shader does that encoding itself.
    pub fn new(gpu: &Gpu, output_format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky = Sky::new(gpu, &frame, &smooth);

        let shadows = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow maps"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: CASCADES as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let uniform = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[uniform(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let frame_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        let (light_layout, light_group) = light_group(device, uniform, &sky, &shadows, &smooth);

        let nothing_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nothing"),
            entries: &[],
        });
        let plants_layout = plants::layout(device);
        let ground = Ground::new(
            gpu,
            [
                &frame_layout,
                &light_layout,
                &nothing_layout,
                &plants_layout,
            ],
            LIGHT_FORMAT,
            DEPTH_FORMAT,
            SAMPLES,
        );
        let layout = |label, third| {
            // The same groups for everything in a pass: see `Ground::new`.
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[
                    Some(&frame_layout),
                    Some(&ground.layout),
                    Some(third),
                    Some(&plants_layout),
                ],
                immediate_size: 0,
            })
        };
        let scene_layout = layout("scene", &light_layout);
        let shadow_layout = layout("shadows", &nothing_layout);
        let sky_pipeline = full_image_pipeline(
            device,
            concat!(
                include_str!("shaders/frame.wgsl"),
                include_str!("shaders/atmosphere.wgsl"),
                include_str!("shaders/light.wgsl"),
                include_str!("shaders/sky.wgsl"),
            ),
            "draw_sky",
            Some(&scene_layout),
            LIGHT_FORMAT,
            Some(SAMPLES),
        );
        let output_pipeline = full_image_pipeline(
            device,
            include_str!("shaders/output.wgsl"),
            "develop",
            None,
            output_format,
            None,
        );
        let plants = Plants::new(
            gpu,
            &frame,
            plants_layout,
            &Targets {
                scene: &scene_layout,
                shadow: &shadow_layout,
                light: LIGHT_FORMAT,
                depth: DEPTH_FORMAT,
                samples: SAMPLES,
            },
        );
        Self {
            output_format,
            nothing: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("nothing"),
                layout: &nothing_layout,
                entries: &[],
            }),
            plants,
            roads: Roads::new(gpu),
            built: Built::new(
                gpu,
                [&scene_layout, &shadow_layout],
                LIGHT_FORMAT,
                DEPTH_FORMAT,
                SAMPLES,
            ),
            frame,
            frame_group,
            light_group,
            sky,
            ground,
            water: Water::new(gpu, &scene_layout, LIGHT_FORMAT, DEPTH_FORMAT, SAMPLES),
            shadow_maps: std::array::from_fn(|layer| {
                shadows.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer as u32,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            }),
            sky_pipeline,
            output_pipeline,
            smooth,
            image: None,
        }
    }

    /// Takes the prepared textures and models from a folder, and those that a
    /// project brings along. Until then, and if that fails, the ground has plain
    /// colours and nothing grows on it.
    pub fn load(
        &mut self,
        gpu: &Gpu,
        library: &Path,
        project: &[(String, PathBuf)],
    ) -> Result<(), String> {
        self.ground.load(gpu, library)?;
        self.plants.load(gpu, library, project)
    }

    /// A picture of every asset, for the interface.
    pub fn portraits(&self) -> &[Portrait] {
        self.plants.portraits()
    }

    /// About how many there are of each planting that is shown, in the whole world.
    pub fn census(&mut self, gpu: &Gpu, world: World<'_>) -> Vec<(Id, u64)> {
        // All that growing has to know of the frame. The next picture replaces it.
        let uniforms = FrameUniforms {
            half_size: world.heights.size() * 0.5,
            spacing: world.terrain.spacing(),
            ..bytemuck::Zeroable::zeroed()
        };
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&uniforms));
        self.roads.follow(gpu, world.roads);
        self.plants.census(gpu, &world, &self.roads.lists)
    }

    /// The forms of every plant, rock and model that was loaded.
    pub fn forms(&self) -> &[Form] {
        self.plants.forms()
    }

    /// What [`Renderer::picture`] returns and [`Renderer::show`] draws onto.
    pub fn output_format(&self) -> wgpu::TextureFormat {
        self.output_format
    }

    /// Draws the scene into the renderer's own image, `size` pixels large.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        world: World<'_>,
        view: &View,
        size: UVec2,
        timer: Option<&GpuTimer>,
    ) {
        let camera = &view.camera;
        let heights = world.heights;
        let aspect = size.x as f32 / size.y as f32;
        let sun = world.scene.sun.direction();
        let view_projection = frame::view_projection(camera, aspect);
        let half_height = (camera.fov * 0.5).tan();
        let reach = ground::finest_reach(half_height);
        let visible = Volume::new(view_projection);
        let seen = Selection::new(heights, camera.eye, reach, &visible);
        let (nearest, furthest) = seen.depths(camera.eye, camera.forward());
        let cascades = frame::cascades(camera, aspect, sun, nearest, furthest);
        let casting = cascades.map(|cascade| {
            Selection::new(heights, camera.eye, reach, &Volume::new(cascade.matrix))
        });
        let mut views = vec![&seen];
        views.extend(&casting);
        let batches = self.ground.upload(gpu, &views);
        self.roads.follow(gpu, world.roads);
        self.ground.show(gpu, world.terrain, &self.roads.lists);
        self.built
            .follow(gpu, world.roads, heights, world.revision, view.settled);
        self.water.upload(gpu, world.pools);

        let uniforms = FrameUniforms {
            view_projection,
            eye: camera.eye,
            half_size: heights.size() * 0.5,
            right: camera.right() * half_height * aspect,
            spacing: world.terrain.spacing(),
            up: camera.up() * half_height,
            floor: floor(heights),
            forward: camera.forward(),
            grid: f32::from(view.grid),
            sun,
            reach,
            sea: world.scene.sea.unwrap_or(-1.0e6),
            snow: f32::from(world.scene.sea.is_none()),
            haze: f32::from(!view.clear_air),
            time: view.time,
            brush: view.brush.map_or(Vec4::ZERO, |ring| {
                vec4(ring.at.x, ring.at.y, ring.radius, ring.inner)
            }),
            cascades,
        };
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&uniforms));

        if self.image.as_ref().is_none_or(|image| image.size != size) {
            self.image = Some(self.new_image(gpu, size));
        }
        let image = self.image.as_ref().expect("it was just made");

        self.sky.update(
            &mut encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("sky maps"),
                timestamp_writes: timer.map(GpuTimer::first_pass),
            }),
        );
        let pixels = size.y as f32 / (2.0 * half_height);
        let volumes = (&visible, &cascades[..]);
        self.plants.grow(
            gpu,
            encoder,
            (&world, &self.roads.lists),
            camera.eye,
            volumes,
            pixels,
        );
        for (index, (map, batch)) in self.shadow_maps.iter().zip(&batches[1..]).enumerate() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadows"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: map,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            pass.set_bind_group(2, &self.nothing, &[]);
            pass.set_bind_group(3, self.plants.group(), &[]);
            self.ground.draw_shadow(&mut pass, batch);
            let seen = Volume::new(cascades[index].matrix);
            self.built
                .draw_shadow(&mut pass, camera.eye, &seen, index as u32);
            self.plants.draw_shadow(&mut pass, index);
        }

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &image.edges,
                depth_slice: None,
                resolve_target: Some(&image.light),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &image.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(2, &self.light_group, &[]);
        pass.set_bind_group(3, self.plants.group(), &[]);
        self.ground.draw(&mut pass, &batches[0]);
        self.built.draw(&mut pass, camera.eye, &visible);
        self.plants.draw(&mut pass);
        self.water.draw(&mut pass, world.scene.sea.is_some());
        self.built.draw_water(&mut pass);
        pass.set_pipeline(&self.sky_pipeline);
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
    pub fn picture(&mut self, gpu: &Gpu, world: World<'_>, view: &View, size: UVec2) -> Vec<u8> {
        let texture = image_texture(
            &gpu.device,
            "picture",
            size,
            self.output_format,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let target = texture.create_view(&Default::default());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        // A picture shows everything as it is.
        let view = View {
            settled: true,
            ..*view
        };
        self.draw(gpu, &mut encoder, world, &view, size, None);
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
        let device = &gpu.device;
        let on_chip =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
        let view = |label, format, samples, usage| {
            image_texture(device, label, size, format, samples, usage)
                .create_view(&Default::default())
        };
        let light = view(
            "light",
            LIGHT_FORMAT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("output"),
            layout: &self.output_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&light),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.smooth),
                },
            ],
        });
        Image {
            size,
            light,
            edges: view("edges", LIGHT_FORMAT, SAMPLES, on_chip),
            depth: view("depth", DEPTH_FORMAT, SAMPLES, on_chip),
            group,
        }
    }
}

/// Where the walls around the world end: a little below its lowest point.
pub fn floor(heights: &HeightField) -> f32 {
    let (lowest, highest) = heights.range();
    lowest - 40.0 - 0.1 * (highest - lowest)
}

/// Everything in light.wgsl that surfaces need to be lit.
fn light_group(
    device: &wgpu::Device,
    uniform: impl Fn(u32, wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry,
    sky: &Sky,
    shadows: &wgpu::Texture,
    smooth: &wgpu::Sampler,
) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    let stage = wgpu::ShaderStages::FRAGMENT;
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stage,
        ty,
        count: None,
    };
    let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("light"),
        entries: &[
            entry(
                0,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            texture_entry(1, stage, true),
            texture_entry(2, stage, true),
            entry(
                3,
                texture(
                    wgpu::TextureSampleType::Float { filterable: true },
                    wgpu::TextureViewDimension::D3,
                ),
            ),
            uniform(4, stage),
            entry(
                5,
                texture(
                    wgpu::TextureSampleType::Depth,
                    wgpu::TextureViewDimension::D2Array,
                ),
            ),
            entry(
                6,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            ),
        ],
    });
    let shadow_view = shadows.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("shadows"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    });
    use wgpu::BindingResource::{Sampler, TextureView};
    let resources = [
        Sampler(smooth),
        TextureView(&sky.transmittance),
        TextureView(&sky.sky),
        TextureView(&sky.air),
        sky.light.as_entire_binding(),
        TextureView(&shadow_view),
        Sampler(&shadow_sampler),
    ];
    let entries: Vec<_> = resources
        .into_iter()
        .zip(0..)
        .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("light"),
        layout: &layout,
        entries: &entries,
    });
    (layout, group)
}

fn image_texture(
    device: &wgpu::Device,
    label: &str,
    size: UVec2,
    format: wgpu::TextureFormat,
    sample_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// A pipeline whose vertex shader, `cover`, fills the whole image. With
/// `behind_samples` it only fills what nothing else has covered.
fn full_image_pipeline(
    device: &wgpu::Device,
    source: &str,
    fragment: &str,
    layout: Option<&wgpu::PipelineLayout>,
    format: wgpu::TextureFormat,
    behind_samples: Option<u32>,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(fragment),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("cover"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: behind_samples.map(|_| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: behind_samples.unwrap_or(1),
            ..Default::default()
        },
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
