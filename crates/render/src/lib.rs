//! Draws a scene with wgpu. Knows nothing about windows or the interface.

mod camera;
mod frame;
mod ground;
mod materials;

pub use materials::Splat;
mod plants;
mod roads;
mod sky;
mod structures;
mod surfaces;
mod timer;
mod town;
mod water;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::{Mat4, UVec2, Vec2, Vec4, vec3, vec4};
use studio_core::{Gpu, HeightField, Id, Network, Pool, Scene, Terrain, read_texture};

use frame::{CASCADES, FrameUniforms, SHADOW_SIZE, Volume};
use ground::{Ground, Selection, texture_entry};
use plants::{Plants, Targets};
use roads::Roads;
use sky::Sky;
use structures::Built;
use town::Towns;
use water::Water;

pub use camera::Camera;
pub use plants::{Portrait, turn};
pub use studio_assets::library::Form;
pub use timer::GpuTimer;
pub use town::SKINS;
pub use studio_town::{Detail, Lot, Manner, Service, Settled};

/// Light is added up in linear HDR and turned into display colours at the very end.
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Samples per pixel along edges. Apple's GPUs resolve these on the chip,
/// without keeping them in memory.
const SAMPLES: u32 = 4;
/// The tangent of half the angle of a normal lens.
const NORMAL_LENS: f32 = 0.414;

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
    /// How large the finished picture is shown, which may be larger than it is
    /// drawn. Frames are blended at this size. Zero for the size it is drawn at.
    pub shown: UVec2,
    /// Blend frames over time. Without it every frame stands on its own.
    pub blended: bool,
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
    splat: Splat,
    plants: Plants,
    roads: Roads,
    built: Built,
    towns: Towns,
    water: Water,
    /// Stands where the light does not belong, in shadow passes.
    nothing: wgpu::BindGroup,
    /// One view of the shadow texture for each cascade.
    shadow_maps: [wgpu::TextureView; CASCADES],
    sky_pipeline: wgpu::RenderPipeline,
    output_pipeline: wgpu::RenderPipeline,
    smooth: wgpu::Sampler,
    image: Option<Image>,
    history: Option<History>,
    history_pipeline: wgpu::RenderPipeline,
    blend: wgpu::Buffer,
    /// Counts frames, for the shake of the camera.
    frame_count: u32,
}

/// The scene at its own resolution, before it is scaled into place.
struct Image {
    size: UVec2,
    light: wgpu::TextureView,
    edges: wgpu::TextureView,
    depth: wgpu::TextureView,
}

/// What the frames before showed, at the size of the window. Two take turns:
/// one is read while the other is written.
struct History {
    size: UVec2,
    frames: [wgpu::TextureView; 2],
    /// Which of them holds the latest frame.
    latest: usize,
    /// How the camera looked then, unshaken.
    seen_from: Option<Mat4>,
    /// How many frames in a row the camera has stood still.
    still: u32,
    /// One for writing each of the two, and one for showing each.
    blends: [wgpu::BindGroup; 2],
    shows: [wgpu::BindGroup; 2],
    /// The image that these groups read.
    of_image: UVec2,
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
                include_str!("shaders/clouds.wgsl"),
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
        let history_pipeline = full_image_pipeline(
            device,
            include_str!("shaders/history.wgsl"),
            "remember",
            None,
            LIGHT_FORMAT,
            None,
        );
        let blend = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blend of frames"),
            size: size_of::<BlendUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let targets = Targets {
            scene: &scene_layout,
            shadow: &shadow_layout,
            light: LIGHT_FORMAT,
            depth: DEPTH_FORMAT,
            samples: SAMPLES,
        };
        let plants = Plants::new(gpu, &frame, plants_layout, &targets);
        let towns = Towns::new(gpu, &targets);
        Self {
            output_format,
            nothing: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("nothing"),
                layout: &nothing_layout,
                entries: &[],
            }),
            plants,
            towns,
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
            splat: Splat::new(gpu),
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
            history: None,
            history_pipeline,
            blend,
            frame_count: 0,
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
        self.towns.load(gpu, library)?;
        self.ground.load(gpu, library)?;
        self.plants.load(gpu, library, project)
    }

    /// A picture of every asset, for the interface.
    /// What the ground is made of, as it was baked for the last frame drawn.
    pub fn splat(&self) -> &Splat {
        &self.splat
    }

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
        self.roads.follow(gpu, self.towns.with_paths(world.roads));
        self.plants
            .census(gpu, &world, &self.roads.lists, &self.towns)
    }

    /// The buildings, poles and cables of the scene drawn last, as far as they
    /// are known.
    pub fn settled(&self) -> &Arc<Settled> {
        self.towns.settled()
    }

    /// Whether parts of a town are still being built.
    pub fn is_building(&self) -> bool {
        self.towns.is_busy()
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
        let steady = frame::view_projection(camera, aspect);
        // The camera shakes by less than a pixel, differently in every frame, so
        // that frames blended together see between the pixels.
        self.frame_count = self.frame_count.wrapping_add(1);
        let shake = if view.blended {
            let index = self.frame_count % 16 + 1;
            (Vec2::new(halton(index, 2), halton(index, 3)) - 0.5) * 2.0 / size.as_vec2()
        } else {
            Vec2::ZERO
        };
        let view_projection = Mat4::from_translation(vec3(shake.x, shake.y, 0.0)) * steady;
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
        // Through a long lens everything is closer.
        let zoom = (NORMAL_LENS / half_height).max(1.0);
        self.towns
            .follow(gpu, &world, camera.eye, zoom, view.settled);
        // From here on there are paths between the houses, too.
        let roads = self.towns.with_paths(world.roads).clone();
        let world = World { roads: &roads, ..world };
        self.roads.follow(gpu, world.roads);
        self.built.follow(gpu, &world, view.settled);
        self.built.look_closely(gpu, &world, camera.eye, zoom, view.settled);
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
            clouds: vec4(world.scene.clouds, 0.0, 0.0, 0.0),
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
            sky::Weather { time: view.time, sun, clouds: world.scene.clouds, size: heights.size() },
        );
        let pixels = size.y as f32 / (2.0 * half_height);
        let volumes = (&visible, &cascades[..]);
        self.plants.grow(
            gpu,
            encoder,
            (&world, &self.roads.lists, &self.towns),
            camera.eye,
            volumes,
            pixels,
        );
        // Where trees stand decides where leaves fall, so the ground follows them.
        self.splat
            .follow(gpu, encoder, &world, self.plants.cover());
        self.ground
            .show(gpu, world.terrain, &self.roads.lists, &self.splat, &self.towns);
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
            self.towns
                .draw_shadow(&mut pass, &cascades[index], index as u32);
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
                    // Blending frames finds out where each pixel was before.
                    store: wgpu::StoreOp::Store,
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
        self.towns.draw(&mut pass, &visible);
        self.plants.draw(&mut pass);
        self.water.draw(&mut pass, world.scene.sea.is_some());
        self.built.draw_water(&mut pass);
        pass.set_pipeline(&self.sky_pipeline);
        pass.draw(0..3, 0..1);
        self.towns
            .draw_cables(&mut pass, camera.eye, zoom, &visible);
        drop(pass);
        let shown = if view.shown == UVec2::ZERO {
            size
        } else {
            view.shown
        };
        self.remember(gpu, encoder, (steady, shake), shown, view.blended);
    }

    /// Blends the frame that was just drawn into the history.
    fn remember(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        (steady, shake): (Mat4, Vec2),
        shown: UVec2,
        blended: bool,
    ) {
        let image = self.image.as_ref().expect("the frame was just drawn");
        let fits = |history: &History| history.size == shown && history.of_image == image.size;
        if !self.history.as_ref().is_some_and(fits) {
            self.history = Some(self.new_history(gpu, shown));
        }
        let history = self.history.as_mut().expect("it was just made");
        let first = !blended || history.seen_from.is_none();
        // Standing still, frames gather until the picture is as good as it gets.
        let still = history
            .seen_from
            .is_some_and(|before| before.abs_diff_eq(steady, 1e-6));
        history.still = if still {
            history.still.saturating_add(1)
        } else {
            0
        };
        let fresh = if history.still > 0 {
            (1.0 / (history.still as f32 + 1.0)).max(1.0 / 64.0)
        } else {
            0.1
        };
        let uniforms = BlendUniforms {
            before: history.seen_from.unwrap_or(steady),
            back: steady.inverse(),
            shake,
            fresh,
            first: f32::from(first),
            still: f32::from(still),
            _pad: [0.0; 3],
        };
        gpu.queue
            .write_buffer(&self.blend, 0, bytemuck::bytes_of(&uniforms));
        history.seen_from = Some(steady);
        let next = 1 - history.latest;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("history"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &history.frames[next],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.history_pipeline);
        pass.set_bind_group(0, &history.blends[next], &[]);
        pass.draw(0..3, 0..1);
        history.latest = next;
    }

    /// How many frames in a row have been blended without the camera moving.
    pub fn still_frames(&self) -> u32 {
        self.history.as_ref().map_or(0, |history| history.still)
    }

    fn new_history(&self, gpu: &Gpu, size: UVec2) -> History {
        let device = &gpu.device;
        let image = self.image.as_ref().expect("the frame was just drawn");
        let frame = |label| {
            image_texture(
                device,
                label,
                size,
                LIGHT_FORMAT,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default())
        };
        let frames = [frame("history"), frame("history, other")];
        let blend = |written: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("blend of frames"),
                layout: &self.history_pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&image.light),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&image.depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&frames[1 - written]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.smooth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: self.blend.as_entire_binding(),
                    },
                ],
            })
        };
        let show = |shown: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("output"),
                layout: &self.output_pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&frames[shown]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.smooth),
                    },
                ],
            })
        };
        History {
            size,
            blends: [blend(0), blend(1)],
            shows: [show(0), show(1)],
            frames,
            latest: 0,
            seen_from: None,
            still: 0,
            of_image: image.size,
        }
    }

    /// Scales the image drawn last into the viewport set on `pass`.
    pub fn show(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(history) = &self.history {
            pass.set_pipeline(&self.output_pipeline);
            pass.set_bind_group(0, &history.shows[history.latest], &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// Draws a picture on its own and returns its pixels in the output format, from the top.
    pub fn picture(&mut self, gpu: &Gpu, world: World<'_>, view: &View, size: UVec2) -> Vec<u8> {
        self.photo(gpu, world, view, size, 1)
    }

    /// Like [`Renderer::picture`], but with `frames` frames from a camera that
    /// shakes by less than a pixel, gathered into one. Edges and leaves get
    /// smooth, as if the picture were drawn many times larger.
    pub fn photo(
        &mut self,
        gpu: &Gpu,
        world: World<'_>,
        view: &View,
        size: UVec2,
        frames: u32,
    ) -> Vec<u8> {
        // A picture shows everything as it is, in every frame that goes into it.
        let view = View {
            shown: size,
            blended: frames > 1,
            settled: true,
            ..*view
        };
        // The history begins anew with these frames.
        self.history = None;
        for _ in 1..frames {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            self.draw(gpu, &mut encoder, world, &view, size, None);
            gpu.queue.submit([encoder.finish()]);
            // Hundreds of frames would otherwise pile up.
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        }
        let view = &view;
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
        self.draw(gpu, &mut encoder, world, view, size, None);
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
        Image {
            size,
            light,
            edges: view("edges", LIGHT_FORMAT, SAMPLES, on_chip),
            // Kept, because blending frames needs it.
            depth: view(
                "depth",
                DEPTH_FORMAT,
                SAMPLES,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            ),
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
            texture_entry(7, stage, true),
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
        TextureView(&sky.clouds),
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

/// Matches `Blend` in history.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BlendUniforms {
    before: Mat4,
    back: Mat4,
    shake: Vec2,
    fresh: f32,
    first: f32,
    still: f32,
    _pad: [f32; 3],
}

/// Points spread evenly over a square, one after the other (Halton, 1964).
fn halton(index: u32, base: u32) -> f32 {
    let (mut index, mut fraction, mut result) = (index, 1.0, 0.0);
    while index > 0 {
        fraction /= base as f32;
        result += fraction * (index % base) as f32;
        index /= base;
    }
    result
}
