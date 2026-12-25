//! The picture that is shown, blurred, for cards of dark glass that lie on it.

use glam::UVec2;
use studio_core::Gpu;

use crate::{full_image_pipeline, image_texture};

/// Rows of the blurred picture. However large the window is, it costs the same.
const ROWS: u32 = 180;
/// Finer steps than on a screen, or a dark picture would show bands.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;

const SOURCE: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Varyings(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y));
}

// The mean of the sixteen pixels around it.
@fragment
fn shrink(in: Varyings) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(picture));
    var sum = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let way = vec2f(f32(i & 1), f32(i >> 1u)) * 2.0 - 1.0;
        sum += textureSampleLevel(picture, smooth_sampler, in.uv + way * texel, 0.0).rgb;
    }
    return vec4f(0.25 * sum, 1.0);
}

fn along(uv: vec2f, way: vec2f) -> vec3f {
    const WIDE = 3.6;
    let texel = way / vec2f(textureDimensions(picture));
    var sum = vec4f(0.0);
    for (var i = -6; i <= 6; i++) {
        // Between the pixels, so that each step takes two of them.
        let off = 1.5 * f32(i);
        let weight = exp(-0.5 * off * off / (WIDE * WIDE));
        sum += weight * vec4f(textureSampleLevel(picture, smooth_sampler, uv + off * texel, 0.0).rgb, 1.0);
    }
    return sum.rgb / sum.a;
}

@fragment
fn across(in: Varyings) -> @location(0) vec4f {
    return vec4f(along(in.uv, vec2f(1.0, 0.0)), 1.0);
}

// Its colours get a little stronger, or it would look like fog.
@fragment
fn down(in: Varyings) -> @location(0) vec4f {
    let colour = along(in.uv, vec2f(0.0, 1.0));
    let grey = dot(colour, vec3f(0.2126, 0.7152, 0.0722));
    return vec4f(clamp(mix(vec3f(grey), colour, 1.45), vec3f(0.0), vec3f(1.0)), 1.0);
}
";

pub struct Frost {
    shrink: wgpu::RenderPipeline,
    across: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    rooms: Option<Rooms>,
    /// How often its pictures were made anew.
    pub made: u32,
}

struct Rooms {
    size: UVec2,
    /// The picture as it is shown, twice as large as the others, and those.
    seen: wgpu::TextureView,
    soft: [wgpu::TextureView; 2],
    /// What each step reads.
    reads: [wgpu::BindGroup; 3],
}

impl Frost {
    /// `format` is that of the picture as it is shown.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let pipeline = |entry| full_image_pipeline(device, SOURCE.into(), entry, None, FORMAT, None);
        Self {
            shrink: pipeline("shrink"),
            across: pipeline("across"),
            down: pipeline("down"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("frost"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            format,
            rooms: None,
            made: 0,
        }
    }

    /// Blurs what `show` draws into a picture with the sides of `shown`.
    pub fn blur(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        shown: UVec2,
        show: impl FnOnce(&mut wgpu::RenderPass<'_>),
    ) {
        let size = UVec2::new((ROWS * shown.x / shown.y.max(1)).clamp(1, 8 * ROWS), ROWS);
        if self.rooms.as_ref().is_none_or(|it| it.size != size) {
            self.rooms = Some(self.make(gpu, size));
            self.made += 1;
        }
        let rooms = self.rooms.as_ref().expect("they have just been made");
        show(&mut pass(encoder, &rooms.seen));
        let steps = [(&self.shrink, &rooms.soft[0]), (&self.across, &rooms.soft[1]), (&self.down, &rooms.soft[0])];
        for ((pipeline, target), reads) in steps.into_iter().zip(&rooms.reads) {
            let mut pass = pass(encoder, target);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, reads, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    /// What has been blurred last.
    pub fn picture(&self) -> &wgpu::TextureView {
        &self.rooms.as_ref().expect("something has been blurred").soft[0]
    }

    fn make(&self, gpu: &Gpu, size: UVec2) -> Rooms {
        let device = &gpu.device;
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let room = |size, format| image_texture(device, "frost", size, format, 1, usage).create_view(&Default::default());
        let (seen, soft) = (room(2 * size, self.format), [room(size, FORMAT), room(size, FORMAT)]);
        let group = |pipeline: &wgpu::RenderPipeline, view| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frost"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            })
        };
        let reads = [group(&self.shrink, &seen), group(&self.across, &soft[0]), group(&self.down, &soft[1])];
        Rooms { size, seen, soft, reads }
    }
}

fn pass<'a>(encoder: &'a mut wgpu::CommandEncoder, target: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("frost"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}
