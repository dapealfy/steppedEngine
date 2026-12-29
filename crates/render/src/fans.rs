//! Sheets of water in the air: beside a fast tyre, along the bow of a boat, and as a crown
//! around what falls in. A sheet is made of ribs, lines of water that left at one moment. The
//! GPU knows where each of them flies, and draws what lies between two that follow each other.
//! See fans.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use studio_core::Gpu;

/// So many ribs can be in the air. The oldest make room for new ones.
const MOST: usize = 1536;
/// After so many seconds nothing is left of a rib but drops. Matches fans.wgsl.
const LASTS: f32 = 1.5;
/// Two ribs of a sheet follow each other within so many seconds, and lie no further apart than
/// this, in metres. Else it was torn off between them.
const FOLLOWS: (f32, f32) = (0.12, 2.6);
/// Pieces across a sheet, from its lower to its upper edge, with six corners each. Matches fans.wgsl.
const CORNERS: u32 = 6 * 12;

/// A line of water that leaves at a moment, from the lower edge of a sheet to its upper one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rib {
    /// The same number for all ribs of a sheet, in the order in which they lie beside each other.
    pub key: u32,
    /// When and where it leaves the water, on the clock that [`crate::View::time`] counts.
    pub time: f32,
    pub place: Vec3,
    /// How fast its lower end flies, and its upper one, in metres a second.
    pub low: Vec3,
    pub high: Vec3,
    /// How much water is in it, from 0 to 1.
    pub thick: f32,
    /// How high the water stands there.
    pub level: f32,
}

/// Matches `RibA` and `RibB` in fans.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Drawn {
    place: Vec3,
    born: f32,
    low: Vec3,
    thick: f32,
    high: Vec3,
    level: f32,
    /// Metres along the sheet, 1 if the next rib belongs to it as well, and a number of its own.
    along: f32,
    joins: f32,
    luck: f32,
    _pad: f32,
}

pub struct Fans {
    buffer: wgpu::Buffer,
    /// Sorted by their keys, each with how many metres along its sheet it lies.
    ribs: Vec<(Rib, f32)>,
}

const RIB: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
const NEXT: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4];

const fn layout(attributes: &[wgpu::VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout { array_stride: size_of::<Drawn>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes }
}

impl Fans {
    /// The same buffer twice: a rib, and the one after it.
    pub const LAYOUTS: [wgpu::VertexBufferLayout<'static>; 2] = [layout(&RIB), layout(&NEXT)];

    pub fn new(gpu: &Gpu) -> Self {
        Self {
            buffer: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sheets of water"),
                size: (MOST * size_of::<Drawn>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            ribs: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.ribs.clear();
    }

    /// Adds those that have just left the water at a time, in seconds, and forgets those that have
    /// come down. Has to know about every frame.
    pub fn go_on(&mut self, gpu: &Gpu, time: f32, fresh: &[Rib]) {
        for it in fresh {
            add(&mut self.ribs, *it);
        }
        // A clock that went back has begun anew.
        self.ribs.retain(|(it, _)| (-0.1..LASTS).contains(&(time - it.time)));
        if self.ribs.len() > MOST {
            let mut times: Vec<f32> = self.ribs.iter().map(|(it, _)| it.time).collect();
            times.sort_by(|a, b| b.total_cmp(a));
            self.ribs.retain(|(it, _)| it.time > times[MOST]);
        }
        // Those of a sheet stay in their order.
        self.ribs.sort_by_key(|(it, _)| it.key);
        let drawn = drawn(&self.ribs);
        if !drawn.is_empty() {
            gpu.queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&drawn));
        }
    }

    /// With the pipeline and every group of the pass of the water bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        if self.ribs.len() > 1 {
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, self.buffer.slice(..));
            pass.set_vertex_buffer(1, self.buffer.slice(size_of::<Drawn>() as u64..));
            pass.draw(0..CORNERS, 0..self.ribs.len() as u32 - 1);
        }
    }
}

/// One more rib, at the end of its sheet.
fn add(ribs: &mut Vec<(Rib, f32)>, it: Rib) {
    let last = ribs.iter().rev().find(|(last, _)| last.key == it.key);
    let along = last.map_or(0.0, |(last, along)| along + last.place.distance(it.place).max(0.02));
    ribs.push((it, along % 4096.0));
}

/// Ribs in their order, as the GPU gets them.
fn drawn(ribs: &[(Rib, f32)]) -> Vec<Drawn> {
    let follows = |a: &Rib, b: &Rib| a.key == b.key && (b.time - a.time).abs() < FOLLOWS.0 && a.place.distance(b.place) < FOLLOWS.1;
    let each = ribs.iter().enumerate().map(|(index, (it, along))| {
        let next = ribs.get(index + 1).filter(|(next, further)| follows(it, next) && further > along);
        Drawn {
            place: it.place,
            born: it.time,
            low: it.low,
            thick: it.thick,
            high: it.high,
            level: it.level,
            along: *along,
            joins: f32::from(next.is_some()),
            luck: (it.key as f32 * 0.618_034).fract(),
            _pad: 0.0,
        }
    });
    each.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    /// Two sheets at once, one of which was torn off for a moment.
    #[test]
    fn ribs_of_a_sheet_are_joined_and_no_others() {
        let rib = |key: u32, time: f32| Rib { key, time, place: vec3(8.0 * time, 0.0, key as f32), ..Rib::default() };
        let mut ribs = Vec::new();
        for step in 0..10 {
            let time = 0.03 * step as f32;
            add(&mut ribs, rib(7, time));
            if !(0.08..0.20).contains(&time) {
                add(&mut ribs, rib(3, time));
            }
        }
        ribs.sort_by_key(|(it, _)| it.key);
        let whole = drawn(&ribs);
        let joined: Vec<bool> = whole.iter().map(|it| it.joins > 0.5).collect();
        // Those of 3 first: three ribs, a gap, and three more.
        assert_eq!(joined[..6], [true, true, false, true, true, false], "{joined:?}");
        assert!(joined[6..15].iter().all(|it| *it) && !joined[15], "{joined:?}");
        // What is torn where stays there when the oldest ribs are gone.
        ribs.retain(|(it, _)| it.time > 0.1);
        assert!(drawn(&ribs).iter().all(|it| whole.iter().any(|was| was.place == it.place && was.along == it.along)));
    }
}
