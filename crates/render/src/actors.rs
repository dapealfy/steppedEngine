//! What moves in Play. The person is built anew in the world's coordinates every
//! frame and drawn with the town's shader, and so gets the same light and shadows as
//! the houses; cars.rs draws the cars. Frames are blended as if the world stood
//! still, so whatever moves says where it was in the frame before, and the blending
//! finds its pixels there instead of smearing them.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use studio_core::Gpu;
use studio_town::{Corner, Mesh};

/// How many movers the blending of frames knows about. Matches history.wgsl.
pub const MOVERS: usize = 64;
/// The screen is divided into so many tiles across and down. Each knows which movers
/// it shows, so that no pixel has to look at all of them. Matches history.wgsl.
pub const TILES: [usize; 2] = [32, 20];

/// Something that moves, as it was drawn in this frame and in the one before:
/// from its own frame into the world, and a box around it in its own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    pub now: Mat4,
    pub before: Mat4,
    pub low: Vec3,
    pub high: Vec3,
}

impl Mover {
    /// Whether it moved since the frame before.
    pub fn moves(&self) -> bool {
        !self.now.abs_diff_eq(self.before, 1e-6)
    }
}

/// A mover as the blending of frames sees it. Matches `Mover` in history.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct MoverData {
    /// From the world into its own frame now, and from there into the world before.
    back: Mat4,
    then: Mat4,
    /// The box around it, and between which depths of the picture that lies. The closer one is
    /// below zero if only the pixels of a body go along.
    low: Vec4,
    high: Vec4,
}

#[derive(Default)]
pub struct Actors {
    corners: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
    count: u32,
    /// So many more after them are glass that one looks through.
    panes: u32,
    movers: Vec<Mover>,
}

impl Actors {
    /// Replaces what is drawn. An empty mesh draws nothing.
    pub fn set(&mut self, gpu: &Gpu, mesh: &Mesh, movers: &[Mover]) {
        self.movers = movers.to_vec();
        let indices: Vec<u32> = mesh.indices.iter().chain(&mesh.small).chain(&mesh.panes).copied().collect();
        self.panes = mesh.panes.len() as u32;
        self.count = indices.len() as u32 - self.panes;
        if indices.is_empty() {
            return;
        }
        let fill = |buffer: &mut Option<wgpu::Buffer>, bytes: &[u8], usage, label| {
            let fits = buffer.as_ref().is_some_and(|it| it.size() >= bytes.len() as u64);
            if !fits {
                // Room to grow, so that a new car does not need a new buffer every frame.
                let size = (bytes.len() as u64).next_power_of_two().max(1 << 16);
                *buffer = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            }
            let buffer = buffer.as_ref().expect("it was just made");
            gpu.queue.write_buffer(buffer, 0, bytes);
        };
        let corners: &[Corner] = &mesh.corners;
        fill(&mut self.corners, bytemuck::cast_slice(corners), wgpu::BufferUsages::VERTEX, "movers");
        fill(&mut self.indices, bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX, "movers");
    }

    pub fn clear(&mut self) {
        (self.count, self.panes) = (0, 0);
        self.movers.clear();
    }

    /// With the town's pipeline, and every group of the scene pass bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, cascade: Option<u32>) {
        let (Some(corners), Some(indices)) = (&self.corners, &self.indices) else { return };
        if self.count == 0 {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        let instance = cascade.unwrap_or(0);
        pass.draw_indexed(0..self.count, 0, instance..instance + 1);
    }

    /// Its glass comes after what is solid behind it, with the pipeline that draws the glass of towns.
    pub fn draw_panes(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) {
        let (Some(corners), Some(indices)) = (&self.corners, &self.indices) else { return };
        if self.panes == 0 {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(self.count..self.count + self.panes, 0, 0..1);
    }

    pub fn movers(&self) -> &[Mover] {
        &self.movers
    }

    /// Whether anything moved since the frame before.
    pub fn moved(&self) -> bool {
        self.movers.iter().any(Mover::moves)
    }
}

/// What moves, for the blending of frames. Matches the end of `Blend` in history.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Moving {
    movers: [MoverData; MOVERS],
    /// One bit for each mover that a tile shows, row by row from the top.
    tiles: [[u32; MOVERS / 32]; TILES[0] * TILES[1]],
}

/// Bodies and parts of them. Of what is in their boxes only bodies go along: a hand that writes leaves the
/// paper where it is, and whoever walks the grass around their feet.
pub fn bodies(movers: &[Mover]) -> impl Iterator<Item = (&Mover, bool)> {
    movers.iter().map(|it| (it, true))
}

/// Everything else. All that is in its box goes along.
pub fn things(movers: &[Mover]) -> impl Iterator<Item = (&Mover, bool)> {
    movers.iter().map(|it| (it, false))
}

/// Puts together what moves, as seen through a camera that turns the world into its
/// picture by `view`. What stands still is found where it was without that. If there
/// are too many, the last ones are left out.
pub fn blend<'a>(movers: impl Iterator<Item = (&'a Mover, bool)>, view: Mat4) -> Moving {
    let mut moving = Moving::zeroed();
    let mut count = 0;
    for (mover, body) in movers.filter(|it| it.0.moves()) {
        if count == MOVERS {
            break;
        }
        let Some(([from, to], [far, near])) = tiles_of(mover, view) else { continue };
        moving.movers[count] = MoverData {
            back: mover.now.inverse(),
            then: mover.before,
            low: mover.low.extend(far),
            high: mover.high.extend(if body { -near } else { near }),
        };
        for row in from[1]..=to[1] {
            for tile in &mut moving.tiles[row * TILES[0]..][from[0]..=to[0]] {
                tile[count / 32] |= 1 << (count % 32);
            }
        }
        count += 1;
    }
    moving
}

/// The first and the last tile that a mover covers, across and down, and the depths of
/// what is the furthest away of it and the closest.
fn tiles_of(mover: &Mover, view: Mat4) -> Option<([[usize; 2]; 2], [f32; 2])> {
    let shown = view * mover.now;
    let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
    let (mut far, mut near) = (f32::MAX, 0.0_f32);
    let mut behind = 0;
    for corner in 0..8 {
        let pick = |bit: usize, a: f32, b: f32| if corner >> bit & 1 == 0 { a } else { b };
        let at = Vec3::new(
            pick(0, mover.low.x, mover.high.x),
            pick(1, mover.low.y, mover.high.y),
            pick(2, mover.low.z, mover.high.z),
        );
        let clip = shown * at.extend(1.0);
        if clip.w < 0.05 {
            behind += 1;
            continue;
        }
        (far, near) = (far.min(clip.z / clip.w), near.max(clip.z / clip.w));
        let at = Vec2::new(0.5 + 0.5 * clip.x / clip.w, 0.5 - 0.5 * clip.y / clip.w);
        (low, high) = (low.min(at), high.max(at));
    }
    if behind == 8 {
        return None;
    }
    if behind > 0 {
        // Part of it is behind the camera, so it may be anywhere.
        return Some(([[0, 0], [TILES[0] - 1, TILES[1] - 1]], [0.98 * far, f32::MAX]));
    }
    // The camera shakes by less than a pixel.
    let (low, high) = (low - 0.004, high + 0.004);
    if high.min_element() < 0.0 || low.max_element() > 1.0 {
        return None;
    }
    let tile = |at: Vec2| [0, 1].map(|axis| ((at[axis] * TILES[axis] as f32) as usize).min(TILES[axis] - 1));
    Some(([tile(low.max(Vec2::ZERO)), tile(high)], [0.98 * far, 1.02 * near]))
}

#[cfg(test)]
mod tests {
    use glam::camera::rh;
    use glam::vec3;

    use super::*;

    fn someone(place: Vec3) -> Mover {
        Mover {
            now: Mat4::from_translation(place),
            before: Mat4::from_translation(place - Vec3::X * 0.02),
            low: vec3(-0.5, 0.0, -0.5),
            high: vec3(0.5, 1.8, 0.5),
        }
    }

    #[test]
    fn tiles_know_who_is_in_them() {
        let view = rh::proj::directx::perspective_infinite_reverse(1.0, 1.6, 0.1)
            * rh::view::look_to_mat4(vec3(0.0, 1.0, 0.0), Vec3::NEG_Z, Vec3::Y);
        let far = someone(vec3(0.0, 0.0, -40.0));
        let behind = someone(vec3(0.0, 0.0, 40.0));
        let close = someone(vec3(-0.3, 0.0, -0.2));
        let still = Mover { before: far.now, ..far };
        let moving = blend(things(&[still, behind, far, close]), view);
        let middle = (TILES[1] / 2) * TILES[0] + TILES[0] / 2;
        assert_eq!(moving.tiles[middle][0], 0b11, "who stands still is not in the list, nor who is behind the camera");
        assert_eq!(moving.tiles[0][0] & 1, 0, "somebody far away is not in the corner");
        assert_eq!(moving.tiles[0][0] & 2, 2, "somebody around the camera may be anywhere");
        let shown = moving.tiles.iter().filter(|it| it[0] & 1 != 0).count();
        assert!((1..=4).contains(&shown), "{shown} tiles for somebody 40 m away");
        // What stands far behind them has another depth than they have.
        let depth = |ahead: f32| 0.1 / ahead;
        let [low, high] = [moving.movers[0].low.w, moving.movers[0].high.w];
        assert!(low < depth(40.5) && depth(39.5) < high, "{low} to {high}");
        assert!(depth(43.0) < low && high < depth(37.0), "{low} to {high}");
        let head = blend(bodies(&[far]).chain(things(&[far])), view);
        assert_eq!([head.movers[0].high.w, head.movers[1].high.w], [-high, high], "a limb comes first and says that it is one");
        // Everybody that fits is there, and the others do no harm.
        let many: Vec<Mover> = (0..100).map(|it| someone(vec3(it as f32 * 0.1 - 5.0, 0.0, -20.0))).collect();
        let moving = blend(things(&many), view);
        let known = moving.tiles.iter().fold([0; 2], |sum, it| [sum[0] | it[0], sum[1] | it[1]]);
        assert_eq!(known, [u32::MAX; 2]);
    }
}
