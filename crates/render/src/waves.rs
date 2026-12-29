//! Wind waves for the sea and the lakes, added up from thousands of single ones
//! on the GPU. See waves.wgsl.

use std::f32::consts::{PI, TAU};

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, vec2};
use studio_core::{Gpu, Swell, Wave};
use wgpu::util::DeviceExt;

/// Places along each side of a square. Matches waves.wgsl.
const SIDE: usize = 256;
pub const SQUARES: usize = 3;
/// How wide each square of water is before it repeats, in metres. None is a
/// multiple of another, so that no pattern shows. Matches water_engine.wgsl.
const SIZES: [f32; SQUARES] = [233.0, 34.0, 5.3];
/// Waves longer than this belong to the square, and the rest to the next one.
const SHORTEST: [f32; SQUARES] = [10.0, 1.6, 0.0];
/// Seconds after which all waves are where they began.
const PERIOD: f32 = 1024.0;
/// How far crests are drawn together.
const PULL: f32 = 0.9;
const GRAVITY: f32 = 9.81;
/// Surface tension over density.
const TENSION: f32 = 7.4e-5;

/// Waves that one wind has raised.
struct Raised {
    /// The mean of the highest third, from trough to crest, in metres.
    height: f32,
    /// Seconds between the crests of the highest waves.
    period: f32,
    /// Which way they run, as east and south.
    way: Vec2,
    /// How closely they keep to it.
    narrow: f32,
    /// How much the highest waves stand out from the others.
    peaked: f32,
}

/// The trade wind blows from the east-south-east, as the clouds drift, and a long
/// swell comes in from the ocean. So high they are on the open sea: behind the island and where one
/// can surf there is less of them. See `open` in surf.rs of studio-core.
const SEA: [Raised; 2] = [
    Raised { height: 0.66, period: 4.2, way: vec2(-0.93, -0.37), narrow: 9.0, peaked: 3.3 },
    Raised { height: 1.35, period: 9.0, way: vec2(0.45, -0.89), narrow: 40.0, peaked: 5.0 },
];

impl Raised {
    /// How much of the sea's energy waves have that turn so many radians a
    /// second (JONSWAP, Hasselmann 1973), and run at an angle to its way.
    fn energy(&self, turn: f32, angle: f32) -> f32 {
        let peak = TAU / self.period;
        let ratio = peak / turn;
        let wide = if turn < peak { 0.07 } else { 0.09 };
        let near = (-0.5 * ((turn / peak - 1.0) / wide).powi(2)).exp();
        let scale = 0.3125 * self.height * self.height * peak.powi(4) * (1.0 - 0.287 * self.peaked.ln());
        let total = scale * turn.powi(-5) * (-1.25 * ratio.powi(4)).exp() * self.peaked.powf(near);
        // Short waves run in more directions than long ones (Mitsuyasu 1975).
        let spread = if turn < peak { ratio.powi(-5) } else { ratio.powf(2.5) };
        let s = (self.narrow * spread).max(0.6);
        // The gamma functions that make all directions add up to one.
        let share = (s + 0.25 + 1.0 / (32.0 * s + 8.0)).sqrt() / (2.0 * PI.sqrt());
        total * share * (0.5 * angle).cos().abs().powf(2.0 * s)
    }
}

/// Numbers that look random, always the same ones.
struct Luck(u64);

impl Luck {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1_u64 << 24) as f32
    }

    /// Two numbers that scatter around zero the way measurements do.
    fn pair(&mut self) -> Vec2 {
        let far = (-2.0 * self.next().max(1e-7).ln()).sqrt();
        Vec2::from_angle(TAU * self.next()) * far
    }
}

/// How many waves fit into a square, east and south, at an index of the transform.
fn count(index: usize) -> f32 {
    if index < SIDE / 2 { index as f32 } else { index as f32 - SIDE as f32 }
}

/// The height and phase of every wave, square after square.
fn spectrum() -> Vec<[f32; 4]> {
    let mut luck = Luck(20_261_222);
    let mut all = Vec::with_capacity(SQUARES * SIDE * SIDE);
    for (square, size) in SIZES.into_iter().enumerate() {
        let step = TAU / size;
        let longest = if square == 0 { f32::MAX } else { SHORTEST[square - 1] };
        let own: Vec<Vec2> = (0..SIDE * SIDE)
            .map(|index| {
                // Everyone draws lots, so that a change of one square leaves the others alone.
                let lot = luck.pair();
                let k = vec2(count(index % SIDE), count(index / SIDE)) * step;
                let long = k.length();
                if long == 0.0 {
                    return Vec2::ZERO;
                }
                let length = TAU / long;
                if length >= longest || length < SHORTEST[square] || length < 2.6 * size / SIDE as f32 {
                    return Vec2::ZERO;
                }
                let turn = (GRAVITY * long + TENSION * long.powi(3)).sqrt();
                let energy: f32 = SEA.iter().map(|it| it.energy(turn, k.angle_to(it.way))).sum();
                let faster = (GRAVITY + 3.0 * TENSION * long * long) / (2.0 * turn);
                lot * (energy * faster / long).sqrt() * step * 0.5
            })
            .collect();
        for index in 0..SIDE * SIDE {
            let (x, z) = (index % SIDE, index / SIDE);
            let against = own[(SIDE - z) % SIDE * SIDE + (SIDE - x) % SIDE];
            all.push([own[index].x, own[index].y, against.x, -against.y]);
        }
    }
    all
}

/// The highest of these waves, for whatever floats on the sea. They hold nine
/// tenths of its power.
pub fn swell() -> Swell {
    const MOST: usize = 320;
    /// Depths where the waves of each square come in. Matches `sea_waves` in water.wgsl.
    const DEPTHS: [[f32; 2]; 2] = [[0.4, 9.0], [0.1, 3.0]];
    let base = TAU / PERIOD;
    let mut waves: Vec<Wave> = (spectrum().iter().take(2 * SIDE * SIDE).enumerate())
        .filter(|(_, it)| it[0] != 0.0 || it[1] != 0.0)
        .map(|(index, it)| {
            let (square, own) = (index / (SIDE * SIDE), index % (SIDE * SIDE));
            let turns = vec2(count(own % SIDE), count(own / SIDE)) * TAU / SIZES[square];
            let long = turns.length();
            let speed = (GRAVITY * long + TENSION * long.powi(3)).sqrt();
            // A picture shows each of its values in the middle of a texel. Every
            // wave counts twice, because its mirror image runs with it.
            let half_a_texel = Vec2::splat(0.5 * SIZES[square] / SIDE as f32);
            let start = Vec2::from_angle(-turns.dot(half_a_texel)).rotate(vec2(it[0], it[1]));
            Wave { turns, speed: (speed / base).round() * base, height: 2.0 * start, depths: DEPTHS[square] }
        })
        .collect();
    waves.sort_by(|a, b| b.height.length_squared().total_cmp(&a.height.length_squared()));
    waves.truncate(MOST);
    Swell { waves, coasts: true }
}

/// Matches `Now` in waves.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Now {
    sizes: [f32; 4],
    time: f32,
    period: f32,
    pull: f32,
    _pad: f32,
}

pub struct Waves {
    /// How far the water of each square has moved: east, up and south.
    pub moved: wgpu::TextureView,
    /// Its slopes, the mean of their squares, and how close it is to breaking.
    pub leaning: wgpu::TextureView,
    now: wgpu::Buffer,
    rows: wgpu::ComputePipeline,
    columns: wgpu::ComputePipeline,
    halve: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    halves: Vec<(wgpu::BindGroup, u32)>,
    /// The moment that the maps show.
    shown: Option<f32>,
}

impl Waves {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let map = |label, mip_level_count| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: SIDE as u32,
                    height: SIDE as u32,
                    depth_or_array_layers: SQUARES as u32,
                },
                mip_level_count,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let levels = SIDE.ilog2() + 1;
        let moved = map("moving water", 1);
        let leaning = map("slopes of water", levels);
        let layers = |texture: &wgpu::Texture, level: Option<u32>| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_mip_level: level.unwrap_or(0),
                mip_level_count: level.map(|_| 1),
                ..Default::default()
            })
        };
        let now = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("waves now"),
            size: size_of::<Now>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let waves = spectrum();
        let spectrum = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("spectrum of waves"),
            contents: bytemuck::cast_slice(&waves),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let fields = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("waves on their way"),
            size: (waves.len() * 32) as u64,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("waves"),
            source: wgpu::ShaderSource::Wgsl(wgsl!("shaders/waves.wgsl").into()),
        });
        let stage = wgpu::ShaderStages::COMPUTE;
        let buffer = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: stage,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let written = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: stage,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::Rgba16Float,
                view_dimension: wgpu::TextureViewDimension::D2Array,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("waves"),
            entries: &[
                buffer(0, wgpu::BufferBindingType::Uniform),
                buffer(1, wgpu::BufferBindingType::Storage { read_only: true }),
                buffer(2, wgpu::BufferBindingType::Storage { read_only: false }),
                written(3),
                written(4),
            ],
        });
        let halving = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("halve waves"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: stage,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                written(6),
            ],
        });
        let pipeline = |entry: &str, group: &wgpu::BindGroupLayout| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        use wgpu::BindingResource::TextureView;
        let group = |layout: &wgpu::BindGroupLayout, first: u32, resources: Vec<wgpu::BindingResource<'_>>| {
            let entries: Vec<_> = resources
                .into_iter()
                .zip(first..)
                .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("waves"), layout, entries: &entries })
        };
        let halves = (1..levels)
            .map(|level| {
                let (from, to) = (layers(&leaning, Some(level - 1)), layers(&leaning, Some(level)));
                let group = group(&halving, 5, vec![TextureView(&from), TextureView(&to)]);
                (group, (SIDE as u32 >> level).div_ceil(8))
            })
            .collect();
        Self {
            rows: pipeline("rows", &layout),
            columns: pipeline("columns", &layout),
            halve: pipeline("halve", &halving),
            group: group(
                &layout,
                0,
                vec![
                    now.as_entire_binding(),
                    spectrum.as_entire_binding(),
                    fields.as_entire_binding(),
                    TextureView(&layers(&moved, Some(0))),
                    TextureView(&layers(&leaning, Some(0))),
                ],
            ),
            halves,
            now,
            moved: layers(&moved, None),
            leaning: layers(&leaning, None),
            shown: None,
        }
    }

    /// Moves the waves on to a time in seconds.
    pub fn update(&mut self, gpu: &Gpu, pass: &mut wgpu::ComputePass<'_>, time: f32) {
        if self.shown == Some(time) {
            return;
        }
        self.shown = Some(time);
        let now = Now {
            sizes: [SIZES[0], SIZES[1], SIZES[2], 1.0],
            time: time.rem_euclid(PERIOD),
            period: PERIOD,
            pull: PULL,
            _pad: 0.0,
        };
        gpu.queue.write_buffer(&self.now, 0, bytemuck::bytes_of(&now));
        pass.set_bind_group(0, &self.group, &[]);
        for pipeline in [&self.rows, &self.columns] {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(SIDE as u32, SQUARES as u32, 1);
        }
        pass.set_pipeline(&self.halve);
        for (group, groups) in &self.halves {
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(*groups, *groups, SQUARES as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What floats has to go up and down with the waves that one sees.
    #[test]
    fn a_few_waves_hold_most_of_the_height() {
        let all: f32 = spectrum().iter().flatten().map(|it| it * it).sum();
        let swell = swell();
        // Every wave is a cosine, whose square is a half on average.
        let some: f32 = swell.waves.iter().map(|it| 0.5 * it.height.length_squared()).sum();
        println!("{} of {all}", some / all);
        assert!(some > 0.85 * all, "{} of the power", some / all);
        let open = vec2(-3000.0, 3000.0);
        assert!((swell.height(open, 20.0, 5.0)).abs() < 2.5);
        assert_eq!(swell.height(open, 0.05, 5.0), 0.0);
    }

    /// The waves have to be as high together as the winds that raised them say,
    /// and as steep as the sea is in such a breeze.
    #[test]
    fn waves_are_as_high_as_their_wind_raises_them() {
        let waves = spectrum();
        let mut spread = 0.0;
        let mut steep = 0.0;
        for (index, wave) in waves.iter().enumerate() {
            let (square, own) = (index / (SIDE * SIDE), index % (SIDE * SIDE));
            let k = vec2(count(own % SIDE), count(own / SIDE)) * TAU / SIZES[square];
            let power: f32 = wave.iter().map(|it| it * it).sum();
            spread += power;
            steep += power * k.length_squared();
        }
        let height = 4.0 * spread.sqrt();
        let wanted = SEA.iter().map(|it| it.height * it.height).sum::<f32>().sqrt();
        assert!((height / wanted - 1.0).abs() < 0.15, "{height} m instead of {wanted} m");
        // At four metres a second Cox and Munk (1954) measured 0.024, and 0.014 where
        // oil kept the shortest waves down. Those are too short for these squares, too.
        assert!((0.010..0.024).contains(&steep), "mean square of the slopes {steep}");
    }
}
