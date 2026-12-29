//! The darkness below what stands on the ground. A car keeps the sky from the road under it,
//! most of all where its tyres touch, and stands in the way of some of it beside it. Each of
//! them says where it stands, and below.wgsl lays the darkness over everything solid that is
//! close to that plane, once the picture of that is finished: so it lies on kerbs and slopes
//! as on the road, and by night as by day.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use studio_core::Gpu;

use crate::cars::around;
use crate::frame::Volume;

/// How far beside something the ground is darker, in metres, and how far below and above the
/// plane it stands on. Matches below.wgsl.
const BESIDE: f32 = 1.1;
const LOWEST: f32 = -0.45;
const HIGHEST: f32 = 0.32;
/// How high the underside of a car is above the road, in metres.
const UNDERSIDE: f32 = 0.30;
/// How much of its height stands in the way of the sky beside it: it is no wall, and throws
/// some light back.
const IN_THE_WAY: f32 = 0.65;

/// Something that stands on the ground. Matches `Stood` in below.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Stood {
    into: Mat4,
    size: Vec4,
    shape: Vec4,
    feet: [Vec4; 4],
}

impl Stood {
    /// A car or a scooter on its wheels. `now` leads from its own frame into the world. In
    /// that frame `feet` are the lowest places of its wheels with how thick each is, front
    /// left first, and `low` and `high` the corners of a box around it. A wheel that is `gone`
    /// only tells where the ground is. `dark` is how much of the light it keeps away, from 0
    /// to 1.
    pub fn on_wheels(now: Mat4, feet: [Vec4; 4], gone: [bool; 4], (low, high): (Vec3, Vec3), dark: f32) -> Self {
        let places = feet.map(Vec4::truncate);
        let origin = places.iter().sum::<Vec3>() / 4.0;
        // The plane through its wheels, which the body above them leans and dips against.
        let across = (places[0] - places[1] + places[2] - places[3]).normalize_or(Vec3::X);
        let along = (places[0] + places[1] - places[2] - places[3]).normalize_or(Vec3::Z);
        let up = along.cross(across).normalize_or(Vec3::Y);
        let across = up.cross(along);
        let own = Mat4::from_cols(across.extend(0.0), up.extend(0.0), along.extend(0.0), origin.extend(1.0));
        let middle = 0.5 * (low + high) - origin;
        let foot = |index: usize| {
            let off = places[index] - origin;
            Vec4::new(off.dot(across), off.dot(along), 0.5 * feet[index].w, f32::from(!gone[index]))
        };
        Self {
            into: (now * own).inverse(),
            // Mirrors stick out, but shade nothing.
            size: Vec4::new(0.5 * (high.x - low.x) - 0.09, 0.5 * (high.z - low.z), middle.dot(along), dark),
            shape: Vec4::new(UNDERSIDE, IN_THE_WAY * (high.y - origin.y), 0.0, 0.0),
            feet: [0, 1, 2, 3].map(foot),
        }
    }

    /// A box in the world around all that it darkens.
    fn reach(&self) -> (Vec3, Vec3) {
        let half = Vec3::new(self.size.x + BESIDE, 0.0, self.size.y + BESIDE);
        let middle = Vec3::Z * self.size.z;
        around(&self.into.inverse(), middle - half + Vec3::Y * LOWEST, middle + half + Vec3::Y * HIGHEST)
    }
}

pub struct Below {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    list: wgpu::Buffer,
    /// A box around what each of them darkens in this frame.
    reaches: Vec<(Vec3, Vec3)>,
}

impl Below {
    /// The layouts are those of the frame, the maps of the terrain and the light. It draws
    /// into a picture of this format.
    pub fn new(gpu: &Gpu, [frame, terrain, light]: [&wgpu::BindGroupLayout; 3], format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("below what stands"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: true,
                    },
                ),
            ],
        });
        let groups = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("below what stands"),
            bind_group_layouts: &[Some(frame), Some(terrain), Some(light), Some(&layout)],
            immediate_size: 0,
        });
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/below.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("below what stands"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        // It takes light away from what is there, and leaves the marks in the alpha alone.
        let darker = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("below what stands"),
            layout: Some(&groups),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("lie_below"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("shade_below"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(darker), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { layout, pipeline, list: list(device, 32), reaches: Vec::new() }
    }

    /// Replaces what stands there.
    pub fn set(&mut self, gpu: &Gpu, stood: &[Stood]) {
        self.reaches = stood.iter().map(Stood::reach).collect();
        if self.list.size() < size_of_val(stood) as u64 {
            self.list = list(&gpu.device, stood.len().next_power_of_two());
        }
        gpu.queue.write_buffer(&self.list, 0, bytemuck::cast_slice(stood));
    }

    /// Darkens the picture of everything solid, in a pass that draws into it and has the
    /// groups of the frame, the terrain and the light bound. `depth` says how far away all of
    /// that is.
    pub fn draw(&self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>, depth: &wgpu::TextureView, seen: &Volume) {
        let mut shown = (0..).zip(&self.reaches).filter(|(_, it)| seen.touches(it.0, it.1)).map(|it| it.0).peekable();
        if shown.peek().is_none() {
            return;
        }
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("below what stands"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.list.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
            ],
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(3, &group, &[]);
        for instance in shown {
            // The six sides of a box.
            pass.draw(0..36, instance..instance + 1);
        }
    }
}

fn list(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("what stands on the ground"),
        size: (count * size_of::<Stood>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Quat, vec3};

    fn car(now: Mat4) -> Stood {
        let feet = [vec3(0.8, -0.6, 1.3), vec3(-0.8, -0.6, 1.3), vec3(0.8, -0.6, -1.2), vec3(-0.8, -0.6, -1.2)];
        Stood::on_wheels(now, feet.map(|it| it.extend(0.2)), [false; 4], (vec3(-0.95, -0.4, -2.0), vec3(0.95, 0.8, 2.2)), 1.0)
    }

    #[test]
    fn a_car_stands_on_the_plane_of_its_wheels() {
        let now = Mat4::from_rotation_translation(Quat::from_rotation_y(0.7) * Quat::from_rotation_x(0.1), vec3(40.0, 12.0, -7.0));
        let it = car(now);
        for foot in [vec3(0.8, -0.6, 1.3), vec3(-0.8, -0.6, -1.2)] {
            let own = it.into.transform_point3(now.transform_point3(foot));
            assert!(own.y.abs() < 1e-4, "{own}");
            assert!((own.x.abs() - 0.8).abs() < 1e-4 && (own.z.abs() - 1.25).abs() < 1e-4, "{own}");
        }
        // Its middle is a little ahead of that of its wheels.
        assert!((it.size.z - 0.05).abs() < 1e-4, "{}", it.size);
        assert_eq!(it.feet.map(|it| it.w), [1.0; 4]);
    }

    #[test]
    fn the_box_around_its_darkness_holds_the_ground_beside_it() {
        let now = Mat4::from_rotation_translation(Quat::from_rotation_y(0.5), vec3(3.0, 20.0, 9.0));
        let (low, high) = car(now).reach();
        for beside in [vec3(1.8, -0.6, 0.0), vec3(0.0, -0.6, 3.1), vec3(-1.8, -0.6, -2.9)] {
            let at = now.transform_point3(beside);
            assert!(at.cmpge(low).all() && at.cmple(high).all(), "{at} is not between {low} and {high}");
        }
    }
}
