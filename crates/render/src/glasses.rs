//! What people hold in their hands in a club: glasses with something to drink, bottles and
//! shakers. All of them are turned on a lathe around y, and their hand is in the middle.
//! See `hold` in club.wgsl.

use std::f32::consts::TAU;
use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use studio_assets::crowd::Glass;
use studio_core::Gpu;
use wgpu::util::DeviceExt;

/// Further away nobody sees them, in metres.
const SEEN: f32 = 24.0;
/// So many can be held at once.
const MOST: usize = 96;
const ALL: [Glass; Glass::COUNT] = [Glass::Tumbler, Glass::Mint, Glass::Sunrise, Glass::Beer, Glass::Wine, Glass::Bottle, Glass::Shaker];

/// Matches `HeldCorner` in club.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Corner {
    position: [f32; 3],
    /// Which way it faces, and how much of a metal it is, or -1 for something to drink.
    normal: [i8; 4],
    /// The root of its colour, and how rough it is.
    tint: [u8; 4],
}

/// Where one of them is: the rows of what takes it into the world, and its room.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Thing {
    rows: [[f32; 4]; 3],
    room: u32,
}

pub const LAYOUTS: [Option<wgpu::VertexBufferLayout<'static>>; 2] = [
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Corner>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm8x4],
    }),
    Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Thing>() as u64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Uint32],
    }),
];

/// What a part of one looks like.
#[derive(Clone, Copy)]
struct Paint {
    colour: Vec3,
    rough: f32,
    metal: f32,
}

const fn drink(r: f32, g: f32, b: f32) -> Paint {
    Paint { colour: vec3(r, g, b), rough: 0.06, metal: -1.0 }
}

const fn paint(r: f32, g: f32, b: f32, rough: f32) -> Paint {
    Paint { colour: vec3(r, g, b), rough, metal: 0.0 }
}

const CLEAR: Paint = paint(0.86, 0.92, 0.90, 0.05);
const ICE: Paint = drink(0.72, 0.74, 0.72);

#[derive(Default)]
struct Maker {
    corners: Vec<Corner>,
    indices: Vec<u16>,
}

impl Maker {
    fn corner(&mut self, at: Vec3, normal: Vec3, paint: Paint) -> u16 {
        let byte = |it: f32| (it.clamp(0.0, 1.0) * 255.0).round() as u8;
        let signed = |it: f32| (it.clamp(-1.0, 1.0) * 127.0).round() as i8;
        let (n, c) = (normal.normalize_or(Vec3::Y), paint.colour);
        self.corners.push(Corner {
            position: at.to_array(),
            normal: [signed(n.x), signed(n.y), signed(n.z), signed(paint.metal)],
            tint: [byte(c.x.sqrt()), byte(c.y.sqrt()), byte(c.z.sqrt()), byte(paint.rough)],
        });
        (self.corners.len() - 1) as u16
    }

    /// Turns a line around the middle. Its points are how far out and how high they are,
    /// and it leaves what it goes around to its left.
    fn turned(&mut self, line: &[[f32; 2]], paint: Paint) {
        self.shaded(&line.iter().map(|&it| (it, paint)).collect::<Vec<_>>());
    }

    /// The same, with a paint for every point.
    fn shaded(&mut self, line: &[([f32; 2], Paint)]) {
        const SIDES: usize = 16;
        let points: Vec<Vec2> = line.iter().map(|it| Vec2::from(it.0)).collect();
        let faces: Vec<Vec2> = points.windows(2).map(|it| (it[1] - it[0]).normalize_or(Vec2::Y)).map(|it| vec2(it.y, -it.x)).collect();
        for (index, own) in faces.iter().enumerate() {
            // Round where the line bends a little, and with an edge where it bends a lot.
            let with = |other: Option<&Vec2>| other.filter(|it| it.dot(*own) > 0.7).map_or(*own, |it| *it + *own);
            let ends = [with(index.checked_sub(1).and_then(|it| faces.get(it))), with(faces.get(index + 1))];
            let first = self.corners.len() as u16;
            for side in 0..=SIDES {
                let (sin, cos) = (TAU * side as f32 / SIDES as f32).sin_cos();
                for (end, normal) in ends.iter().enumerate() {
                    let at = points[index + end];
                    self.corner(vec3(at.x * cos, at.y, at.x * sin), vec3(normal.x * cos, normal.y, normal.x * sin), line[index + end].1);
                }
            }
            for side in 0..SIDES as u16 {
                let it = first + 2 * side;
                self.indices.extend([it, it + 1, it + 3, it, it + 3, it + 2]);
            }
        }
    }

    /// A rod between two places.
    fn rod(&mut self, from: Vec3, to: Vec3, wide: f32, paint: Paint) {
        let along = (to - from).normalize();
        let (a, b) = along.any_orthonormal_pair();
        let first = self.corners.len() as u16;
        for side in 0..=6 {
            let (sin, cos) = (TAU * side as f32 / 6.0).sin_cos();
            let out = a * cos + b * sin;
            self.corner(from + out * wide, out, paint);
            self.corner(to + out * wide, out, paint);
        }
        for side in 0..6 {
            let it = first + 2 * side;
            self.indices.extend([it, it + 1, it + 3, it, it + 3, it + 2]);
        }
    }

    /// A cube or a leaf: a box so far to all sides of its middle, turned at random.
    fn chunk(&mut self, middle: Vec3, half: Vec3, turn: glam::Quat, paint: Paint) {
        for axis in 0..3 {
            for sign in [-1.0, 1.0] {
                let n = Vec3::AXES[axis] * sign;
                let (a, b) = (Vec3::AXES[(axis + 1) % 3], Vec3::AXES[(axis + 2) % 3]);
                let first = self.corners.len() as u16;
                for (u, v) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    self.corner(middle + turn * ((n + a * u + b * v) * half), turn * n, paint);
                }
                self.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
            }
        }
    }

    fn ice(&mut self, high: f32, wide: f32) {
        for (index, angle) in [0.4_f32, 2.6, 4.5].into_iter().enumerate() {
            let (sin, cos) = angle.sin_cos();
            let turn = glam::Quat::from_euler(glam::EulerRot::XYZ, angle, 1.7 * angle, 0.4);
            self.chunk(vec3(cos * wide, high - 0.004 * index as f32, sin * wide), Vec3::splat(0.0095), turn, ICE);
        }
    }
}

/// What light does not go through, or at least does not come out of again as it was, and
/// then what is clear.
fn made(glass: Glass) -> [Maker; 2] {
    let [mut solid, mut clear] = [Maker::default(), Maker::default()];
    // A straight glass: how far out its foot and its rim are, and how high they are.
    let straight = |clear: &mut Maker, [foot, rim]: [f32; 2], [low, high]: [f32; 2]| {
        clear.turned(&[[0.0, low], [foot - 0.002, low], [foot, low + 0.004], [rim, high]], CLEAR);
        clear.turned(&[[rim, high], [rim - 0.002, high + 0.001], [foot - 0.002, low + 0.010], [0.0, low + 0.010]], CLEAR);
    };
    match glass {
        Glass::Tumbler => {
            straight(&mut clear, [0.036, 0.041], [-0.045, 0.045]);
            let gold = drink(0.80, 0.30, 0.035);
            solid.turned(&[[0.0, -0.034], [0.0335, -0.034], [0.0365, 0.006], [0.0, 0.006]], gold);
            solid.ice(0.008, 0.016);
        }
        Glass::Mint | Glass::Sunrise => {
            straight(&mut clear, [0.029, 0.034], [-0.075, 0.072]);
            let (low, high) = ([0.0265, -0.064], [0.0315, 0.054]);
            if glass == Glass::Mint {
                let (below, above) = (drink(0.42, 0.60, 0.16), drink(0.62, 0.74, 0.40));
                solid.shaded(&[([0.0, -0.064], below), (low, below), (high, above), ([0.0, 0.054], above)]);
                for (angle, up) in [(0.3_f32, 0.066), (1.9, 0.074), (3.4, 0.068), (4.9, 0.078)] {
                    let turn = glam::Quat::from_rotation_y(angle) * glam::Quat::from_rotation_z(0.7);
                    solid.chunk(turn * vec3(0.012, 0.0, 0.0) + Vec3::Y * up, vec3(0.013, 0.0012, 0.0075), turn, paint(0.06, 0.24, 0.035, 0.45));
                }
            } else {
                let (red, orange, yellow) = (drink(0.72, 0.03, 0.02), drink(0.95, 0.22, 0.02), drink(0.98, 0.50, 0.04));
                solid.shaded(&[([0.0, -0.064], red), (low, red), ([0.0282, -0.030], orange), (high, yellow), ([0.0, 0.054], yellow)]);
                // A slice of orange on the rim.
                let turn = glam::Quat::from_rotation_y(0.6) * glam::Quat::from_rotation_x(1.45);
                let first = solid.corners.len();
                solid.turned(&[[0.0, -0.002], [0.024, -0.002], [0.026, 0.0], [0.024, 0.002], [0.0, 0.002]], paint(0.95, 0.36, 0.03, 0.4));
                for it in &mut solid.corners[first..] {
                    let at = turn * Vec3::from(it.position) + vec3(0.024, 0.078, 0.012);
                    let way = turn * vec3(f32::from(it.normal[0]), f32::from(it.normal[1]), f32::from(it.normal[2]));
                    it.position = at.to_array();
                    (it.normal[0], it.normal[1], it.normal[2]) = (way.x as i8, way.y as i8, way.z as i8);
                }
            }
            solid.ice(0.054, 0.013);
            let straw = if glass == Glass::Mint { paint(0.03, 0.03, 0.035, 0.35) } else { paint(0.75, 0.04, 0.05, 0.35) };
            solid.rod(vec3(-0.012, 0.0, 0.004), vec3(0.030, 0.122, -0.008), 0.0028, straw);
        }
        Glass::Beer => {
            let brown = paint(0.085, 0.026, 0.006, 0.07);
            let line = [
                [0.0, -0.095], [0.029, -0.095], [0.0305, -0.091], [0.0305, 0.022], [0.027, 0.045], [0.0165, 0.070], [0.0130, 0.092], [0.0125, 0.104], [0.0142, 0.105],
                [0.0142, 0.113], [0.0095, 0.114], [0.0095, 0.095],
            ];
            solid.turned(&line, brown);
            let (cream, red) = (paint(0.78, 0.70, 0.50, 0.5), paint(0.55, 0.05, 0.03, 0.5));
            let band = |solid: &mut Maker, wide: f32, low: f32, high: f32, paint| solid.turned(&[[wide, low], [wide, high]], paint);
            band(&mut solid, 0.0309, -0.070, -0.052, red);
            band(&mut solid, 0.0309, -0.052, -0.018, cream);
            band(&mut solid, 0.0309, -0.018, 0.0, red);
            solid.turned(&[[0.0170, 0.0702], [0.0136, 0.0902]], cream);
        }
        Glass::Wine => {
            clear.turned(&[[0.0, -0.122], [0.033, -0.122], [0.033, -0.120], [0.007, -0.114], [0.0036, -0.100], [0.0036, -0.050]], CLEAR);
            clear.turned(&[[0.0036, -0.050], [0.012, -0.043], [0.032, -0.018], [0.0375, 0.008], [0.035, 0.036], [0.0305, 0.065]], CLEAR);
            let red = drink(0.20, 0.005, 0.018);
            solid.turned(&[[0.0, -0.043], [0.011, -0.041], [0.0305, -0.017], [0.0350, 0.002], [0.0, 0.002]], red);
        }
        Glass::Bottle => {
            let body = paint(0.24, 0.10, 0.018, 0.06);
            let line = [
                [0.0, -0.110], [0.036, -0.110], [0.038, -0.105], [0.038, 0.060], [0.034, 0.082], [0.017, 0.105], [0.0145, 0.120], [0.0145, 0.160], [0.0165, 0.161],
                [0.0165, 0.172], [0.0, 0.172],
            ];
            solid.turned(&line, body);
            solid.turned(&[[0.0385, -0.080], [0.0385, 0.025]], paint(0.72, 0.62, 0.42, 0.55));
            solid.turned(&[[0.0388, -0.062], [0.0388, -0.050]], paint(0.05, 0.12, 0.09, 0.5));
            solid.turned(&[[0.0388, -0.005], [0.0388, 0.007]], paint(0.05, 0.12, 0.09, 0.5));
            // What it pours through.
            solid.rod(vec3(0.0, 0.165, 0.0), vec3(0.004, 0.205, 0.0), 0.0042, Paint { colour: vec3(0.80, 0.80, 0.82), rough: 0.18, metal: 1.0 });
        }
        Glass::Shaker => {
            let steel = Paint { colour: vec3(0.80, 0.79, 0.78), rough: 0.14, metal: 1.0 };
            let line = [
                [0.0, -0.120], [0.031, -0.120], [0.033, -0.117], [0.0435, 0.026], [0.0445, 0.030], [0.0430, 0.036], [0.036, 0.062], [0.025, 0.078], [0.0235, 0.082],
                [0.0235, 0.108], [0.0205, 0.118], [0.0, 0.122],
            ];
            solid.turned(&line, steel);
        }
    }
    [solid, clear]
}

pub struct Glasses {
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Where the triangles of each of them are, and its first corner: solid, then clear.
    parts: Vec<[(Range<u32>, i32); 2]>,
    things: wgpu::Buffer,
    held: Vec<(Mat4, Glass)>,
    /// What is drawn in this frame, and which of `things` it is.
    batches: Vec<(usize, Range<u32>)>,
}

impl Glasses {
    pub fn new(gpu: &Gpu) -> Self {
        let mut whole = Maker::default();
        let parts = ALL.map(|glass| {
            made(glass).map(|it| {
                let (first, corner) = (whole.indices.len() as u32, whole.corners.len() as i32);
                whole.corners.extend(it.corners);
                whole.indices.extend(it.indices);
                (first..whole.indices.len() as u32, corner)
            })
        });
        if whole.indices.len() % 2 == 1 {
            whole.indices.push(0);
        }
        let buffer = |bytes: &[u8], usage| {
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("glasses"), contents: bytes, usage })
        };
        Self {
            corners: buffer(bytemuck::cast_slice(&whole.corners), wgpu::BufferUsages::VERTEX),
            indices: buffer(bytemuck::cast_slice(&whole.indices), wgpu::BufferUsages::INDEX),
            parts: parts.into(),
            things: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("glasses in hands"),
                size: (MOST * size_of::<Thing>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            held: Vec::new(),
            batches: Vec::new(),
        }
    }

    /// Replaces what is in people's hands.
    pub fn set(&mut self, held: Vec<(Mat4, Glass)>) {
        self.held = held;
    }

    /// Finds out which of them one sees. `room` says in which room a place is.
    pub fn follow(&mut self, gpu: &Gpu, eye: Vec3, zoom: f32, room: impl Fn(Vec3) -> usize) {
        self.batches.clear();
        let mut things: Vec<Thing> = Vec::new();
        for (index, glass) in ALL.into_iter().enumerate() {
            let first = things.len() as u32;
            for (now, _) in self.held.iter().filter(|it| it.1 == glass) {
                let at = now.w_axis.truncate();
                if at.distance(eye) < SEEN * zoom && things.len() < MOST {
                    things.push(Thing { rows: [now.row(0), now.row(1), now.row(2)].map(|it| it.to_array()), room: room(at) as u32 });
                }
            }
            if things.len() as u32 > first {
                self.batches.push((index, first..things.len() as u32));
            }
        }
        if !things.is_empty() {
            gpu.queue.write_buffer(&self.things, 0, bytemuck::cast_slice(&things));
        }
    }

    /// Draws all that is solid of them, or all that is clear, with everything else bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, clear: bool) {
        if self.batches.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_vertex_buffer(1, self.things.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        for (glass, things) in &self.batches {
            let (range, corner) = &self.parts[*glass][usize::from(clear)];
            if !range.is_empty() {
                pass.draw_indexed(range.clone(), *corner, things.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever holds them has to know how far it is from their hand to the rim and the foot.
    #[test]
    fn hands_know_how_large_they_are() {
        for glass in ALL {
            let parts = made(glass);
            let heights = || parts.iter().flat_map(|it| &it.corners).map(|it| it.position[1]);
            let (low, high) = (heights().fold(f32::MAX, f32::min), heights().fold(f32::MIN, f32::max));
            assert!((low + glass.foot()).abs() < 0.004, "{glass:?} begins at {low}");
            assert!(high >= glass.rim() - 0.002, "{glass:?} ends at {high}");
            let out = parts.iter().flat_map(|it| &it.corners).map(|it| vec2(it.position[0], it.position[2]).length()).fold(0.0, f32::max);
            assert!(out < 0.055, "{glass:?} is {out} wide");
            assert!(parts.iter().all(|it| it.corners.len() < usize::from(u16::MAX)));
        }
    }
}
