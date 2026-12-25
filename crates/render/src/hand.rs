//! The hand that holds his phone in front of the player. It is so close to the camera that it gets a
//! picture of its own, which the interface lays over the world: see hand.wgsl. What the phone shows
//! is drawn by the interface as well, onto a page that the glass shines with.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, UVec2, Vec2, Vec3, Vec4, vec4};
use studio_assets::Format;
use studio_assets::hand::{Carried, Corner, MOVES};
use studio_core::Gpu;
use wgpu::util::DeviceExt;

use crate::image_texture;

/// How smooth its outlines are: as many samples as everything solid has.
const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The picture has the colours of a screen already.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const FELT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// So many seconds he needs to come out of the sun or into it.
const FEELS: f32 = 0.12;

/// How he holds it in front of the camera.
#[derive(Clone, Copy, Debug)]
pub struct Grip {
    /// From the phone's own frame into that of the camera, whose x points to the right, y up and z
    /// backwards, in metres, and from there into the picture, with 1 as the furthest depth.
    pub place: Mat4,
    pub lens: Mat4,
    /// How far the thumb goes along with each of `studio_assets::hand::MOVES`.
    pub thumb: [f32; MOVES.len()],
    /// Where in the world his eyes are: there the light is that falls on it. And how far ahead of
    /// them it is seen whether the sun reaches him, in metres.
    pub stands: Vec3,
    pub ahead: f32,
    /// How bright the glass shines on the hand, from 0 to 1.
    pub shines: f32,
    /// Which part of the window the picture is: its upper left corner and its size, from 0 to 1.
    pub window: (Vec2, Vec2),
    /// Since the frame before. Without one it is new.
    pub seconds: Option<f32>,
}

/// Matches `Grip` in hand.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct GripData {
    place: Mat4,
    lens: Mat4,
    thumb: [Vec4; 2],
    stands: Vec4,
    window: Vec4,
    fresh: Vec4,
}

pub struct Hand {
    feel: wgpu::RenderPipeline,
    hold: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    grip: wgpu::Buffer,
    grip_group: wgpu::BindGroup,
    carried: wgpu::Buffer,
    pictures: [wgpu::TextureView; 2],
    fine: wgpu::Sampler,
    eye: wgpu::Buffer,
    felt: wgpu::TextureView,
    /// Of the pages that the interface draws.
    format: wgpu::TextureFormat,
    page: Option<Page>,
    room: Option<Room>,
    /// How often its picture was made anew.
    pub made: u32,
}

struct Page {
    size: UVec2,
    view: wgpu::TextureView,
    group: wgpu::BindGroup,
}

struct Room {
    size: UVec2,
    edges: wgpu::TextureView,
    depth: wgpu::TextureView,
    shown: wgpu::TextureView,
}

impl Hand {
    /// The layouts are those of the frame and of the light. `eye` knows how far the eye of Play is
    /// open, and `format` is that of the pages.
    pub fn new(
        gpu: &Gpu,
        [frame, light]: [&wgpu::BindGroupLayout; 2],
        eye: &wgpu::Buffer,
        format: wgpu::TextureFormat,
        hand: &studio_assets::hand::Hand,
    ) -> Result<Self, String> {
        let device = &gpu.device;
        let grip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grip"),
            entries: &[entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, buffer(wgpu::BufferBindingType::Uniform))],
        });
        let layout = layout(device);
        let groups = |label, last| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(frame), Some(&grip_layout), Some(light), last],
                immediate_size: 0,
            })
        };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hand"),
            source: wgpu::ShaderSource::Wgsl(
                wgsl!(
                    "shaders/frame.wgsl",
                    "shaders/atmosphere.wgsl",
                    "shaders/clouds.wgsl",
                    "shaders/light.wgsl",
                    "shaders/noise.wgsl",
                    "shaders/gloss.wgsl",
                    "shaders/tone.wgsl",
                    "shaders/hand.wgsl",
                )
                .into(),
            ),
        });
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Snorm16x4, 2 => Snorm16x4, 3 => Float32x2, 4 => Unorm8x4, 5 => Uint8x4
        ];
        let corners = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        let pipeline = |label, layout: &wgpu::PipelineLayout, [vertex, fragment]: [&str; 2], solid: bool, format, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: if solid { &corners } else { &[] },
                },
                primitive: wgpu::PrimitiveState { cull_mode: solid.then_some(wgpu::Face::Back), ..Default::default() },
                depth_stencil: solid.then_some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: if solid { SAMPLES } else { 1 }, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let feel = pipeline("the sun on a hand", &groups("the sun on a hand", None), ["everywhere", "feel_the_sun"], false, FELT, Some(wgpu::BlendState::ALPHA_BLENDING));
        let hold = pipeline("hand", &groups("hand", Some(&layout)), ["grasp", "hold"], true, FORMAT, None);
        let filled = |label, bytes: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: bytes, usage });
        let picture = |label, format, coded: Format, blocks: &[u8]| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: hand.side, height: hand.side, depth_or_array_layers: 1 },
                mip_level_count: hand.side.ilog2() + 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            crate::surfaces::upload(gpu, &texture, 0, coded, blocks).map(|()| texture.create_view(&Default::default()))
        };
        let grip = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grip"),
            size: size_of::<GripData>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        // A buffer may not be empty.
        let nobody = [Carried::default()];
        let carried: &[Carried] = if hand.carried.is_empty() { &nobody } else { &hand.carried };
        Ok(Self {
            feel,
            hold,
            layout,
            corners: filled("hand", bytemuck::cast_slice(&hand.corners), wgpu::BufferUsages::VERTEX),
            indices: filled("hand", bytemuck::cast_slice(&hand.indices), wgpu::BufferUsages::INDEX),
            count: hand.indices.len() as u32,
            grip_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("grip"),
                layout: &grip_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: grip.as_entire_binding() }],
            }),
            grip,
            carried: filled("thumb", bytemuck::cast_slice(carried), wgpu::BufferUsages::STORAGE),
            pictures: [
                picture("skin of a hand", wgpu::TextureFormat::Bc7RgbaUnormSrgb, Format::Colour, &hand.skin)?,
                picture("relief of a hand", wgpu::TextureFormat::Bc5RgUnorm, Format::Pair, &hand.relief)?,
            ],
            fine: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("hand"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            }),
            eye: eye.clone(),
            felt: image_texture(device, "the sun on a hand", UVec2::ONE, FELT, 1, usage).create_view(&Default::default()),
            format,
            page: None,
            room: None,
            made: 0,
        })
    }

    /// What the interface draws the page of his phone on, `size` pixels large.
    pub fn page(&mut self, gpu: &Gpu, size: UVec2) -> wgpu::TextureView {
        let size = size.max(UVec2::ONE);
        if let Some(page) = self.page.as_ref().filter(|it| it.size == size) {
            return page.view.clone();
        }
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let view = image_texture(&gpu.device, "page of a phone", size, self.format, 1, usage).create_view(&Default::default());
        use wgpu::BindingResource::{Sampler, TextureView};
        let resources = [
            self.carried.as_entire_binding(),
            TextureView(&self.pictures[0]),
            TextureView(&self.pictures[1]),
            Sampler(&self.fine),
            TextureView(&view),
            self.eye.as_entire_binding(),
            TextureView(&self.felt),
        ];
        let entries: Vec<_> = (0..).zip(resources).map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }).collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("hand"), layout: &self.layout, entries: &entries });
        self.page = Some(Page { size, view: view.clone(), group });
        view
    }

    /// Draws it into a picture of so many pixels, with the frame and the light that have just been
    /// used for the world.
    pub fn draw(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, [frame, light]: [&wgpu::BindGroup; 2], grip: &Grip, size: UVec2) {
        let size = size.max(UVec2::ONE);
        self.make_room(gpu, size);
        if self.page.is_none() {
            self.page(gpu, UVec2::ONE);
        }
        let (Some(room), Some(page)) = (&self.room, &self.page) else { return };
        let (corner, share) = grip.window;
        let [a, b, c, d, e] = grip.thumb;
        let data = GripData {
            place: grip.place,
            lens: grip.lens,
            thumb: [vec4(a, b, c, d), vec4(e, 0.0, 0.0, 0.0)],
            stands: grip.stands.extend(grip.shines),
            window: vec4(corner.x, corner.y, share.x / size.x as f32, share.y / size.y as f32),
            fresh: vec4(grip.seconds.map_or(1.0, |it| 1.0 - (-it / FEELS).exp()), grip.ahead, 0.0, 0.0),
        };
        gpu.queue.write_buffer(&self.grip, 0, bytemuck::bytes_of(&data));
        {
            // The first time there is nothing in it yet.
            let load = if grip.seconds.is_none() { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("the sun on a hand"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.felt,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.feel);
            pass.set_bind_group(0, frame, &[]);
            pass.set_bind_group(1, &self.grip_group, &[]);
            pass.set_bind_group(2, light, &[]);
            pass.draw(0..3, 0..1);
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hand"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &room.edges,
                depth_slice: None,
                resolve_target: Some(&room.shown),
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Discard },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &room.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.hold);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &self.grip_group, &[]);
        pass.set_bind_group(2, light, &[]);
        pass.set_bind_group(3, &page.group, &[]);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
    }

    fn make_room(&mut self, gpu: &Gpu, size: UVec2) {
        if self.room.as_ref().is_some_and(|it| it.size == size) {
            return;
        }
        let on_chip = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
        let kept = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let view = |label, format, samples, usage| image_texture(&gpu.device, label, size, format, samples, usage).create_view(&Default::default());
        self.room = Some(Room {
            size,
            edges: view("edges of a hand", FORMAT, SAMPLES, on_chip),
            depth: view("depth of a hand", DEPTH, SAMPLES, on_chip),
            shown: view("hand", FORMAT, 1, kept),
        });
        self.made += 1;
    }

    /// What has been drawn last.
    pub fn picture(&mut self, gpu: &Gpu) -> &wgpu::TextureView {
        if self.room.is_none() {
            self.make_room(gpu, UVec2::ONE);
        }
        &self.room.as_ref().expect("there is room for it").shown
    }
}

fn entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}

fn buffer(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None }
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let (vertex, fragment) = (wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT);
    let list = buffer(wgpu::BufferBindingType::Storage { read_only: true });
    let picture = |filterable| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("hand"),
        entries: &[
            entry(0, vertex, list),
            entry(1, fragment, picture(true)),
            entry(2, fragment, picture(true)),
            entry(3, fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(4, fragment, picture(true)),
            entry(5, fragment, list),
            entry(6, fragment, picture(true)),
        ],
    })
}
