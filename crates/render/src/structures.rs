//! Draws what roads need besides the ground: kerbs, pavements and bridges. See
//! structures.rs in studio-core, and structures.wgsl.

use std::collections::HashMap;
use std::sync::Arc;
use std::thread::JoinHandle;

use glam::Vec3;
use studio_core::structures::{Corner, Flow, Part, Sheet, Structures, Worn};
use studio_core::{Gpu, Network};
use wgpu::util::DeviceExt;

use crate::World;
use crate::frame::Volume;

/// Drops of mist for each waterfall. Matches falls.wgsl.
const MIST: u32 = 160;

/// So close to worn pavements they are drawn in detail, in metres. Further than
/// twice as far away the details are forgotten.
const CLOSE: f32 = 100.0;

/// Corners, triangles and parts of them that are drawn together.
struct Set {
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    parts: Vec<Part>,
}

impl Set {
    fn new(gpu: &Gpu, made: &Structures) -> Option<Self> {
        let list = |label, contents: &[u8], usage| {
            let about = wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage };
            gpu.device.create_buffer_init(&about)
        };
        (!made.indices.is_empty()).then(|| Self {
            corners: list("corners of structures", bytemuck::cast_slice(&made.corners), wgpu::BufferUsages::VERTEX),
            indices: list("triangles of structures", bytemuck::cast_slice(&made.indices), wgpu::BufferUsages::INDEX),
            parts: made.parts.clone(),
        })
    }

    /// Draws what is close enough and in sight, except for parts that `skip`
    /// says are drawn otherwise.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, eye: Vec3, seen: &Volume, cascade: u32, skip: &dyn Fn(&Part) -> bool) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        for part in &self.parts {
            let near = eye.distance(eye.clamp(part.low, part.high)) < part.reach;
            if near && seen.touches(part.low, part.high) && !skip(part) {
                pass.draw_indexed(part.indices.clone(), 0, cascade..cascade + 1);
            }
        }
    }
}

fn indices_len(bytes: &[u8]) -> u32 {
    (bytes.len() / 4) as u32
}

/// What structures are made from.
#[derive(Clone)]
struct Cause {
    network: Arc<Network>,
    /// Of the ground.
    revision: u64,
    sea: Option<f32>,
}

impl Cause {
    fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.network, &other.network)
            && self.revision == other.revision
            && self.sea == other.sea
    }
}

pub struct Built {
    scene: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    river: wgpu::RenderPipeline,
    sheet: wgpu::RenderPipeline,
    mist: wgpu::RenderPipeline,
    /// Everything, but worn pavements only roughly.
    all: Option<Set>,
    /// Where those are, and the ones close to the camera in detail. Where they
    /// turned out to be empty there is no set.
    worn: Vec<Worn>,
    close: HashMap<u32, Option<Set>>,
    detailing: Option<(u32, JoinHandle<Structures>)>,
    water: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
    sheets: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
    /// How many waterfalls there are.
    falls: u32,
    made_from: Option<Cause>,
    /// Making them takes a while, so it happens beside the drawing.
    making: Option<(Cause, JoinHandle<Structures>)>,
}

impl Built {
    /// `layouts` are those of the scene pass and of the shadow passes.
    pub fn new(
        gpu: &Gpu,
        [scene, shadow]: [&wgpu::PipelineLayout; 2],
        target: wgpu::TextureFormat,
        depth: wgpu::TextureFormat,
        samples: u32,
    ) -> Self {
        let device = &gpu.device;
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
            include_str!("shaders/structures.wgsl"),
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("structures"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let corners = wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Uint32, 2 => Snorm8x4, 3 => Float32, 4 => Float32
            ],
        };
        let pipeline = |layout, vertex: &str, shaded: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(corners.clone())],
                },
                primitive: Default::default(),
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
                    entry_point: Some("shade_structure"),
                    compilation_options: Default::default(),
                    targets: &[Some(target.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let water = concat!(
            include_str!("shaders/frame.wgsl"),
            include_str!("shaders/atmosphere.wgsl"),
            include_str!("shaders/clouds.wgsl"),
            include_str!("shaders/light.wgsl"),
            include_str!("shaders/noise.wgsl"),
            include_str!("../../core/src/terrain/pieces.wgsl"),
            include_str!("shaders/water.wgsl"),
            include_str!("shaders/rivers.wgsl"),
            include_str!("shaders/falls.wgsl"),
        );
        let water = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("flowing water"),
            source: wgpu::ShaderSource::Wgsl(water.into()),
        });
        // See-through, drawn after everything solid, and hiding nothing behind it.
        let see_through = |vertex: &str,
                           fragment: &str,
                           buffers: &[Option<wgpu::VertexBufferLayout<'_>>],
                           writes: bool| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(vertex),
                layout: Some(scene),
                vertex: wgpu::VertexState {
                    module: &water,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth,
                    depth_write_enabled: Some(writes),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: Some(wgpu::FragmentState {
                    module: &water,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let flows = wgpu::VertexBufferLayout {
            array_stride: size_of::<Flow>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32, 2 => Float32x2, 3 => Float32, 4 => Float32
            ],
        };
        let sheets = wgpu::VertexBufferLayout {
            array_stride: size_of::<Sheet>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32, 2 => Float32, 3 => Float32, 4 => Uint32, 5 => Float32
            ],
        };
        Self {
            scene: pipeline(scene, "structure", true),
            shadow: pipeline(shadow, "structure_shadow", false),
            river: see_through("river", "shade_river", &[Some(flows)], true),
            sheet: see_through("sheet", "shade_sheet", &[Some(sheets)], false),
            mist: see_through("mist", "shade_mist", &[], false),
            all: None,
            worn: Vec::new(),
            close: HashMap::new(),
            detailing: None,
            water: None,
            sheets: None,
            falls: 0,
            made_from: None,
            making: None,
        }
    }

    /// Makes them anew if the roads, the ground or the sea have changed. Until they
    /// are ready, the old ones are drawn, unless `wait` asks for the new ones now.
    pub fn follow(&mut self, gpu: &Gpu, world: &World<'_>, wait: bool) {
        let cause = Cause {
            network: world.roads.clone(),
            revision: world.revision,
            sea: world.scene.sea,
        };
        loop {
            let ready = self.making.as_ref().is_some_and(|(_, job)| wait || job.is_finished());
            if ready && let Some((cause, job)) = self.making.take() {
                let structures = job.join().expect("structures are made");
                self.upload(gpu, structures);
                self.made_from = Some(cause);
            }
            let current = self.made_from.as_ref().is_some_and(|made| made.is(&cause));
            if current || self.making.is_some() {
                return;
            }
            let (network, heights, sea) = (cause.network.clone(), world.heights.clone(), cause.sea);
            let job = std::thread::spawn(move || Structures::new(&network, &heights, sea));
            self.making = Some((cause.clone(), job));
            if !wait {
                return;
            }
        }
    }

    /// Makes worn pavements close to the camera in detail, one part after the
    /// other. `zoom` says how much closer a long lens brings everything.
    pub fn look_closely(&mut self, gpu: &Gpu, world: &World<'_>, eye: Vec3, zoom: f32, wait: bool) {
        let Some(network) = self.made_from.as_ref().map(|it| it.network.clone()) else {
            return;
        };
        let away = |it: &Worn| eye.distance(eye.clamp(it.low, it.high)) / zoom;
        self.close.retain(|index, _| self.worn.get(*index as usize).is_some_and(|it| away(it) < 2.0 * CLOSE));
        loop {
            let ready = self.detailing.as_ref().is_some_and(|(_, job)| wait || job.is_finished());
            if ready && let Some((index, job)) = self.detailing.take() {
                let made = job.join().expect("pavements are made");
                self.close.insert(index, Set::new(gpu, &made));
            }
            if self.detailing.is_some() {
                return;
            }
            let missing = self.worn.iter().zip(0..).filter(|(it, index)| away(it) < CLOSE && !self.close.contains_key(index));
            let Some((next, index)) = missing.min_by(|a, b| away(a.0).total_cmp(&away(b.0))) else {
                return;
            };
            let (next, network, heights) = (next.clone(), network.clone(), world.heights.clone());
            self.detailing = Some((index, std::thread::spawn(move || next.made(&network, &heights))));
            if !wait {
                return;
            }
        }
    }

    fn upload(&mut self, gpu: &Gpu, made: Structures) {
        let list = |label, contents: &[u8], usage| {
            (!contents.is_empty()).then(|| {
                gpu.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some(label),
                        contents,
                        usage,
                    })
            })
        };
        self.all = Set::new(gpu, &made);
        self.worn = made.worn;
        self.close.clear();
        // What is being made now was for the last ones.
        self.detailing = None;
        let pair = |label, corners: &[u8], indices: &[u32]| {
            let corners = list(label, corners, wgpu::BufferUsages::VERTEX)?;
            let triangles = bytemuck::cast_slice(indices);
            let indices = list(label, triangles, wgpu::BufferUsages::INDEX)?;
            Some((corners, indices, indices_len(triangles)))
        };
        self.water = pair(
            "flowing water",
            bytemuck::cast_slice(&made.water),
            &made.water_indices,
        );
        self.sheets = pair(
            "falling water",
            bytemuck::cast_slice(&made.sheets),
            &made.sheet_indices,
        );
        self.falls = made.falls;
    }

    /// Rivers, pools and waterfalls, after everything solid. Expects every
    /// group of the scene pass to be bound.
    pub fn draw_water(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((corners, indices, count)) = &self.water {
            pass.set_pipeline(&self.river);
            pass.set_vertex_buffer(0, corners.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..1);
        }
        if let Some((corners, indices, count)) = &self.sheets {
            pass.set_pipeline(&self.sheet);
            pass.set_vertex_buffer(0, corners.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..1);
        }
        if self.falls > 0 {
            pass.set_pipeline(&self.mist);
            pass.draw(0..6, 0..self.falls * MIST);
        }
    }

    fn draw_parts(&self, pass: &mut wgpu::RenderPass<'_>, eye: Vec3, seen: &Volume, cascade: u32) {
        let detailed = |part: &Part| part.worn.is_some_and(|it| self.close.contains_key(&it));
        if let Some(all) = &self.all {
            all.draw(pass, eye, seen, cascade, &detailed);
        }
        for set in self.close.values().flatten() {
            set.draw(pass, eye, seen, cascade, &|_| false);
        }
    }

    /// Expects every group of the scene pass to be bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, eye: Vec3, seen: &Volume) {
        pass.set_pipeline(&self.scene);
        self.draw_parts(pass, eye, seen, 0);
    }

    /// Draws into the shadow map of a cascade, which sees what `seen` holds.
    pub fn draw_shadow(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        eye: Vec3,
        seen: &Volume,
        cascade: u32,
    ) {
        pass.set_pipeline(&self.shadow);
        self.draw_parts(pass, eye, seen, cascade);
    }
}
