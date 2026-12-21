//! Draws what roads need besides the ground: kerbs, pavements and bridges. See
//! structures.rs in studio-core, and structures.wgsl.

use std::sync::Arc;
use std::thread::JoinHandle;

use glam::Vec3;
use studio_core::structures::{Corner, Flow, Part, Sheet, Structures};
use studio_core::{Gpu, HeightField, Network};
use wgpu::util::DeviceExt;

use crate::frame::Volume;

/// Drops of mist for each waterfall. Matches falls.wgsl.
const MIST: u32 = 160;

fn indices_len(bytes: &[u8]) -> u32 {
    (bytes.len() / 4) as u32
}

pub struct Built {
    scene: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    river: wgpu::RenderPipeline,
    sheet: wgpu::RenderPipeline,
    mist: wgpu::RenderPipeline,
    corners: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
    water: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
    sheets: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
    /// How many waterfalls there are.
    falls: u32,
    parts: Vec<Part>,
    /// What they were made from: the roads and the heights of the ground.
    made_from: Option<(Arc<Network>, u64)>,
    /// Making them takes a while, so it happens beside the drawing.
    making: Option<(Arc<Network>, u64, JoinHandle<Structures>)>,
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
                0 => Float32x3, 1 => Uint32, 2 => Float32x3, 3 => Float32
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
            corners: None,
            indices: None,
            water: None,
            sheets: None,
            falls: 0,
            parts: Vec::new(),
            made_from: None,
            making: None,
        }
    }

    /// Makes them anew if the roads or the ground have changed. Until they are
    /// ready, the old ones are drawn, unless `wait` asks for the new ones now.
    pub fn follow(
        &mut self,
        gpu: &Gpu,
        network: &Arc<Network>,
        ground: &HeightField,
        revision: u64,
        wait: bool,
    ) {
        let same =
            |(made, seen): (&Arc<Network>, u64)| Arc::ptr_eq(made, network) && seen == revision;
        if self
            .making
            .as_ref()
            .is_some_and(|(_, _, job)| wait || job.is_finished())
        {
            let (made, seen, job) = self.making.take().expect("it is there");
            let structures = job.join().expect("structures are made");
            self.upload(gpu, structures);
            self.made_from = Some((made, seen));
        }
        let current = self
            .made_from
            .as_ref()
            .is_some_and(|(made, seen)| same((made, *seen)));
        let coming = self
            .making
            .as_ref()
            .is_some_and(|(made, seen, _)| same((made, *seen)));
        if current || coming || self.making.is_some() {
            return;
        }
        let (network, heights) = (network.clone(), ground.clone());
        let job = {
            let network = network.clone();
            std::thread::spawn(move || Structures::new(&network, &heights))
        };
        self.making = Some((network, revision, job));
        if wait {
            self.follow(
                gpu,
                &self.making.as_ref().expect("it was started").0.clone(),
                ground,
                revision,
                true,
            );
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
        self.corners = list(
            "corners of structures",
            bytemuck::cast_slice(&made.corners),
            wgpu::BufferUsages::VERTEX,
        );
        self.indices = list(
            "triangles of structures",
            bytemuck::cast_slice(&made.indices),
            wgpu::BufferUsages::INDEX,
        );
        self.parts = made.parts;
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
        let (Some(corners), Some(indices)) = (&self.corners, &self.indices) else {
            return;
        };
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        for part in &self.parts {
            let near = eye.distance(eye.clamp(part.low, part.high)) < part.reach;
            if near && seen.touches(part.low, part.high) {
                pass.draw_indexed(part.indices.clone(), 0, cascade..cascade + 1);
            }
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
