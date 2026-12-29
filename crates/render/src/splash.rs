//! Water in the air, where something hits it or drives through it, and what crashes
//! throw around. The CPU throws every handful once, and the GPU knows where it flies
//! from then on. See splash.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use studio_core::Gpu;

/// So many handfuls can be in the air. The oldest make room for new ones.
const MOST: usize = 4096;
/// Corners of a handful, which is a cloud of mist or a thread of 34 pieces and 20 drops beside it,
/// with two triangles for each. Matches splash.wgsl.
const CORNERS: u32 = 6 * (1 + 34 + 20);

/// A handful of drops in the air.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spray {
    /// Where it leaves the water, and how fast, in metres a second.
    pub place: Vec3,
    pub velocity: Vec3,
    /// About as wide as this, in metres. It spreads on the way.
    pub size: f32,
    /// Seconds until it is gone.
    pub lasts: f32,
    /// How high the water stands there. What falls back into it can't be seen.
    pub level: f32,
    /// From 0 for lumps of water to 1 for mist that hangs in the air.
    pub fine: f32,
    /// 0 for water, 1 for splinters of glass, 2 for sparks, 3 for dust.
    /// Matches splash.wgsl.
    pub stuff: u8,
}

/// Matches `Thrown` in splash.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Thrown {
    place: Vec3,
    born: f32,
    velocity: Vec3,
    lasts: f32,
    size: f32,
    level: f32,
    /// What it is made of, and behind the point how fine.
    kind: f32,
    luck: f32,
}

pub struct Splashes {
    thrown: wgpu::Buffer,
    /// Where the next one goes.
    next: usize,
    /// When each of them is gone.
    until: Vec<f32>,
}

impl Splashes {
    pub const ATTRIBUTES: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32, 2 => Float32x3, 3 => Float32, 4 => Float32x4
    ];
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Thrown>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &Self::ATTRIBUTES,
    };

    pub fn new(gpu: &Gpu) -> Self {
        Self {
            thrown: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("splashes"),
                size: (MOST * size_of::<Thrown>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            next: 0,
            until: vec![f32::MIN; MOST],
        }
    }

    /// Throws them at a time, in seconds.
    pub fn throw(&mut self, gpu: &Gpu, time: f32, sprays: &[Spray]) {
        // Only the last ones would stay anyway.
        let sprays = &sprays[sprays.len().saturating_sub(MOST)..];
        let fill = |first: usize, sprays: &[Spray]| {
            let thrown: Vec<Thrown> = (first..)
                .zip(sprays)
                .map(|(index, it)| Thrown {
                    place: it.place,
                    born: time,
                    velocity: it.velocity,
                    lasts: it.lasts,
                    size: it.size,
                    level: it.level,
                    kind: f32::from(it.stuff) + 0.99 * it.fine.clamp(0.0, 1.0),
                    luck: (index as f32 * 0.618_034).fract(),
                })
                .collect();
            if !thrown.is_empty() {
                let offset = (first * size_of::<Thrown>()) as u64;
                gpu.queue.write_buffer(&self.thrown, offset, bytemuck::cast_slice(&thrown));
            }
        };
        let room = (MOST - self.next).min(sprays.len());
        fill(self.next, &sprays[..room]);
        fill(0, &sprays[room..]);
        for it in sprays {
            self.until[self.next] = time + it.lasts;
            self.next = (self.next + 1) % MOST;
        }
    }

    /// Those that are in the air at a time, and some between them that are not any more. They lie
    /// at the end of all that were thrown, which may go on at the beginning of the buffer.
    fn alive(&self, time: f32) -> [std::ops::Range<u32>; 2] {
        // A clock that went back has begun anew.
        let flies = |back: usize| (time..time + 60.0).contains(&self.until[(self.next + MOST - back) % MOST]);
        let back = (1..=MOST).rev().find(|&back| flies(back)).unwrap_or(0);
        let wrapped = back.saturating_sub(self.next) as u32;
        [MOST as u32 - wrapped..MOST as u32, (self.next - back.min(self.next)) as u32..self.next as u32]
    }

    /// With the pipeline and every group of the pass of the water bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, time: f32) {
        for range in self.alive(time).into_iter().filter(|it| !it.is_empty()) {
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, self.thrown.slice(..));
            pass.draw(0..CORNERS, range);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_flies_is_drawn() {
        let gpu = Gpu::open().expect("a GPU");
        let mut splashes = Splashes::new(&gpu);
        let throw = |splashes: &mut Splashes, time: f32, count: usize| splashes.throw(&gpu, time, &vec![Spray { lasts: 1.0, ..Spray::default() }; count]);
        let count = |splashes: &Splashes, time: f32| splashes.alive(time).iter().map(|it| it.len()).sum::<usize>();
        assert_eq!(count(&splashes, 5.0), 0);
        throw(&mut splashes, 5.0, 4000);
        assert_eq!(count(&splashes, 5.5), 4000);
        assert_eq!(count(&splashes, 6.5), 0);
        // On into the beginning of the buffer.
        throw(&mut splashes, 7.0, 200);
        assert_eq!(splashes.alive(7.5), [4000..4096, 0..104]);
        throw(&mut splashes, 7.9, 10);
        assert_eq!(count(&splashes, 8.5), 10);
        // The clock begins anew.
        assert_eq!(count(&splashes, -500.0), 0);
    }
}
