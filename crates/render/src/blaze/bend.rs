//! What bends the light on its way to the camera: the shock of an explosion, which runs outwards as a shell of
//! pressed air, and hot air that rises above a fire. output.wgsl looks for both as it finishes the picture.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use studio_core::Gpu;

use super::{Blast, Flame};
use crate::heavens::share;

/// So many of both at a time at most: each of them costs a little in every pixel.
const MOST: usize = 5;
/// How long a shock is seen, in seconds.
const SHOCK: f32 = 0.55;

/// Matches `Bend` in output.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Bend {
    place: Vec3,
    /// How far a shock has come, or how far hot air reaches to each side.
    reach: f32,
    /// How high hot air rises, or 0 for a shock.
    high: f32,
    strong: f32,
    _pad: [f32; 2],
}

/// Matches `Bends` in output.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct All {
    count: [f32; 4],
    bends: [Bend; MOST],
}

pub fn buffer(gpu: &Gpu) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("bent light"),
        size: size_of::<All>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Hands over what matters most to somebody at `eye`.
pub fn set(gpu: &Gpu, buffer: &wgpu::Buffer, eye: Vec3, flames: &[Flame], blasts: &[Blast]) {
    let shocks = blasts.iter().filter(|it| it.since < SHOCK && it.ball == 1.0).map(|it| {
        let reach = it.strong.cbrt() * (1.5 + 30.0 * (1.0 - (-it.since / 0.26).exp()));
        Bend { place: it.place, reach, high: 0.0, strong: (1.0 - it.since / SHOCK).powf(1.4), ..Bend::default() }
    });
    let glows = blasts.iter().filter(|it| it.ball == 1.0 && it.since < 7.0).map(|it| {
        let strong = 1.5 * share(0.25, 1.2, it.since) * (1.0 - share(3.0, 7.0, it.since));
        Bend { place: it.ground, reach: 5.0 * it.strong.cbrt(), high: 15.0 * it.strong.cbrt(), strong, ..Bend::default() }
    });
    let fires = flames.iter().filter(|it| it.high > 0.45).map(|it| {
        let high = it.high.min(1.5);
        Bend { place: it.place, reach: 0.9 + 0.7 * high, high: 2.5 + 2.6 * high, strong: high.min(1.0), ..Bend::default() }
    });
    let mut all: Vec<Bend> = shocks.chain(glows).chain(fires).filter(|it| it.strong > 0.02).collect();
    // How large it looks from there.
    let looms = |it: &Bend| it.strong * it.reach / (it.place.distance(eye) + 1.0);
    all.sort_by(|a, b| looms(b).total_cmp(&looms(a)));
    all.truncate(MOST);
    let mut out = All { count: [all.len() as f32, 0.0, 0.0, 0.0], ..All::default() };
    out.bends[..all.len()].copy_from_slice(&all);
    gpu.queue.write_buffer(buffer, 0, bytemuck::bytes_of(&out));
}
