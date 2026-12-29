//! Rain: drops of clear water that fall through a few boxes of air around the camera, and land on what is below them.
//! Whatever leaves a box at one side comes in again at the other, so it is always as full, and the drops stay where they
//! are in the world while the camera moves among them. A map of what one sees from straight above keeps them out of
//! houses and from under bridges. All of it is drawn over the finished picture. See rain.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat4, Vec3, Vec4, vec3, vec4};
use studio_core::{Gpu, Wind};

use crate::frame::{Cascade, FrameUniforms, Volume};
use crate::{Camera, DEPTH_FORMAT};

/// How fast each kind of drops falls, in metres a second, and how thick half of one is, in metres. Large drops fall
/// faster. They are somewhat larger than real ones, or a screen could not show what they look like.
const KINDS: [(f32, f32); 4] = [(4.8, 0.0013), (5.8, 0.0018), (6.8, 0.0024), (7.8, 0.0032)];
/// So much of the wind takes them along: close to the ground there is less of it.
const TAKEN: f32 = 0.55;
/// Matches the arrays in rain.wgsl.
const BOXES: [Around; 3] = [
    Around { drops: 6000, wide: 4.6, fades: 2.6, ends: 3.8 },
    Around { drops: 60000, wide: 15.0, fades: 8.0, ends: 12.0 },
    Around { drops: 60000, wide: 44.0, fades: 24.0, ends: 36.0 },
];
/// So many drops land where one sees them, on a square of ground that is so many metres wide.
const LANDING: u32 = 8000;
const GROUND: f32 = 24.0;
/// The map of roofs: how wide it is and how far up and down from the camera it reaches, in metres, and how many texels it
/// has to each side. Match rain.wgsl.
const ROOFS: f32 = 64.0;
const UP: f32 = 70.0;
const DOWN: f32 = 50.0;
const TEXELS: u32 = 1024;
/// It is drawn anew as soon as the camera is so far from its middle, in metres, and after so many frames, because more of
/// a town may have been built.
const STRAYS: f32 = 6.0;
const LASTS: u32 = 90;
/// How close to the camera one sees drops, in metres, and how close if there is a roof above it, as in a car.
const NEAREST: f32 = 0.35;
const UNDER_ROOF: f32 = 2.4;
/// Nothing that the camera follows is as fast as this, in metres a second: it is somewhere else.
const FASTEST: f32 = 130.0;

/// A box of air around the camera, and the drops in it while it rains as hard as it can.
struct Around {
    drops: u32,
    /// In metres, to every side.
    wide: f32,
    /// How far away its drops begin to fade, and where the last of them are.
    fades: f32,
    ends: f32,
}

/// Matches `Rain` in rain.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RainUniforms {
    come: [[Vec4; KINDS.len()]; BOXES.len()],
    kinds: [Vec4; KINDS.len()],
    boxes: [Vec4; BOXES.len()],
    first: [u32; 4],
    roofs: Vec4,
    ground: Vec4,
}

pub struct Rain {
    numbers: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    falling: wgpu::RenderPipeline,
    landing: wgpu::RenderPipeline,
    /// The map of roofs, and the frame as it is seen from there.
    roofs: wgpu::TextureView,
    above: (wgpu::Buffer, wgpu::BindGroup),
    /// Where its middle is, and for how many more frames it will do. It is drawn anew when none are left.
    middle: Vec3,
    left: u32,
    /// How hard it rains, from 0 to 1.
    hard: f32,
    /// How far each kind has come since it was made.
    come: [DVec3; KINDS.len()],
    /// Where the camera was, and how fast it goes.
    eye: Vec3,
    goes: Vec3,
}

/// What the map of roofs is drawn with.
pub struct FromAbove<'a> {
    pub map: &'a wgpu::TextureView,
    pub group: &'a wgpu::BindGroup,
    pub cascade: Cascade,
    pub seen: Volume,
}

impl Rain {
    /// The layouts are those of the group with the frame, of one with nothing in it, and of the one that light.wgsl
    /// reads.
    pub fn new(gpu: &Gpu, [frame, nothing, light]: [&wgpu::BindGroupLayout; 3], output: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        };
        let colours = wgpu::TextureSampleType::Float { filterable: true };
        // What it takes of the bindings of output.wgsl, by their numbers there.
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rain"),
            entries: &[
                entry(0, buffer(wgpu::BufferBindingType::Uniform)),
                entry(1, texture(colours, false)),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(3, texture(wgpu::TextureSampleType::Depth, true)),
                entry(4, texture(wgpu::TextureSampleType::Depth, false)),
                entry(5, texture(colours, false)),
                entry(6, buffer(wgpu::BufferBindingType::Storage { read_only: true })),
                entry(13, buffer(wgpu::BufferBindingType::Uniform)),
                entry(14, texture(wgpu::TextureSampleType::Depth, false)),
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rain"),
            source: wgpu::ShaderSource::Wgsl(
                wgsl!(
                    "shaders/frame.wgsl",
                    "shaders/atmosphere.wgsl",
                    "shaders/clouds.wgsl",
                    "shaders/light.wgsl",
                    "shaders/motion.wgsl",
                    "shaders/spots.wgsl",
                    "shaders/tone.wgsl",
                    "shaders/output.wgsl",
                    "shaders/rain.wgsl",
                )
                .into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rain"),
            // The interface comes after the rain in the same pass and uses the second group, so that must not be skipped.
            bind_group_layouts: &[Some(&layout), Some(nothing), Some(light)],
            immediate_size: 0,
        });
        let pipeline = |corners, colours| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("rain"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(corners),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(colours),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: output,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let roofs = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("roofs"),
            size: wgpu::Extent3d { width: TEXELS, height: TEXELS, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let above = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame above the roofs"),
            size: size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let above_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame above the roofs"),
            layout: frame,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: above.as_entire_binding() }],
        });
        Self {
            numbers: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("rain"),
                size: size_of::<RainUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            layout,
            falling: pipeline("fall", "shade_drop"),
            landing: pipeline("land", "shade_crown"),
            roofs: roofs.create_view(&Default::default()),
            above: (above, above_group),
            middle: Vec3::ZERO,
            left: 0,
            hard: 0.0,
            come: [DVec3::ZERO; KINDS.len()],
            eye: Vec3::ZERO,
            goes: Vec3::ZERO,
        }
    }

    /// The groups that the drops in front of each of two pictures need. The others are what output.wgsl reads.
    pub fn groups(&self, gpu: &Gpu, pictures: &[wgpu::TextureView; 2], others: &[(u32, wgpu::BindingResource<'_>)]) -> [wgpu::BindGroup; 2] {
        pictures.each_ref().map(|picture| {
            let mut entries = vec![
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(picture) },
                wgpu::BindGroupEntry { binding: 13, resource: self.numbers.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 14, resource: wgpu::BindingResource::TextureView(&self.roofs) },
            ];
            let used = others.iter().filter(|(binding, _)| [0, 2, 3, 4, 5, 6].contains(binding));
            entries.extend(used.map(|(binding, resource)| wgpu::BindGroupEntry { binding: *binding, resource: resource.clone() }));
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("rain"),
                layout: &self.layout,
                entries: &entries,
            })
        })
    }

    /// Lets it rain so `hard`, from 0 to 1, and as hard as `here` at the camera, which may be under a roof, `passed`
    /// seconds after the frame before.
    pub fn follow(&mut self, gpu: &Gpu, camera: &Camera, wind: &Wind, [hard, here]: [f32; 2], passed: f32) {
        self.hard = hard;
        let blows = TAKEN * wind.speed * vec3(wind.way.x, 0.0, wind.way.y);
        let velocities = KINDS.map(|(fast, _)| blows - fast * Vec3::Y);
        if passed > 0.0 {
            for (come, velocity) in self.come.iter_mut().zip(velocities) {
                *come += (velocity * passed).as_dvec3();
            }
            let goes = (camera.eye - self.eye) / passed;
            let went = goes.length() < FASTEST;
            self.goes = if went { self.goes.lerp(goes, 1.0 - (-passed / 0.05).exp()) } else { Vec3::ZERO };
            self.eye = camera.eye;
        }
        self.left = self.left.saturating_sub(1);
        if hard <= 0.0 {
            self.left = 0;
            return;
        }
        if self.left == 0 || self.middle.distance(camera.eye) > STRAYS {
            (self.middle, self.left) = (camera.eye.round(), LASTS);
        }
        let ahead = 0.36 * GROUND * camera.forward().with_y(0.0).normalize_or_zero();
        let come = (-(camera.eye + ahead) / GROUND).as_dvec3().rem_euclid(DVec3::ONE).as_vec3();
        let mut first = [u32::MAX; 4];
        let mut before = 0;
        for (first, it) in first.iter_mut().zip(&BOXES) {
            *first = before;
            before += it.drops;
        }
        let uniforms = RainUniforms {
            come: BOXES.map(|it| {
                let middle = (camera.eye + camera.forward() * it.ahead()).as_dvec3();
                self.come.map(|come| ((come - middle) / f64::from(it.wide)).rem_euclid(DVec3::ONE).as_vec3().extend(0.0))
            }),
            kinds: std::array::from_fn(|kind| (velocities[kind] - self.goes).extend(KINDS[kind].1)),
            boxes: BOXES.map(|it| vec4(it.wide, it.ahead(), it.fades, it.ends)),
            first,
            roofs: self.middle.with_y(self.middle.y + UP).extend(UNDER_ROOF + (NEAREST - UNDER_ROOF) * (here / hard).min(1.0)),
            ground: vec4(come.x, come.z, ahead.x, ahead.z),
        };
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&uniforms));
    }

    /// What the map of roofs has to be drawn with in this frame, if it is out of date. Call this once in every frame, after
    /// [`Rain::follow`].
    pub fn looks_down(&self, gpu: &Gpu, uniforms: FrameUniforms) -> Option<FromAbove<'_>> {
        if self.left != LASTS {
            return None;
        }
        // East is to the right and north is up.
        let (half, deep, top) = (0.5 * ROOFS, UP + DOWN, self.middle.y + UP);
        let matrix = Mat4::from_cols(
            vec4(1.0 / half, 0.0, 0.0, 0.0),
            vec4(0.0, 0.0, -1.0 / deep, 0.0),
            vec4(0.0, -1.0 / half, 0.0, 0.0),
            vec4(-self.middle.x / half, self.middle.z / half, top / deep, 1.0),
        );
        let cascade = Cascade::of_lamp(matrix, ROOFS / TEXELS as f32);
        let own = FrameUniforms { cascades: [cascade; crate::frame::CASCADES], sun: Vec3::Y, ..uniforms };
        gpu.queue.write_buffer(&self.above.0, 0, bytemuck::bytes_of(&own));
        Some(FromAbove { map: &self.roofs, group: &self.above.1, cascade, seen: Volume::new(matrix) })
    }

    /// Draws the drops over the finished picture, with one of its [`Rain::groups`], the group with nothing in it and the
    /// one that light.wgsl reads.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, groups: [&wgpu::BindGroup; 3]) {
        if self.hard <= 0.0 {
            return;
        }
        pass.set_pipeline(&self.landing);
        for (number, group) in (0..).zip(groups) {
            pass.set_bind_group(number, group, &[]);
        }
        pass.draw(0..4, 0..(self.hard.min(1.0) * LANDING as f32) as u32);
        pass.set_pipeline(&self.falling);
        let mut first = 0;
        for it in &BOXES {
            let falling = (self.hard.min(1.0) * it.drops as f32).ceil() as u32;
            pass.draw(0..4, first..first + falling);
            first += it.drops;
        }
    }
}

impl Around {
    /// How far ahead of the camera its middle is: hardly any of its drops should fall behind that.
    fn ahead(&self) -> f32 {
        0.36 * self.wide
    }
}
