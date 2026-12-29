//! Waves that cars, boats and people make in water: rings where they touch it, wakes
//! behind them, and foam where the water breaks. See ripples.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, Vec4, vec2};
use studio_core::Gpu;

use crate::splash::Spray;
use crate::wake::{MARKS, Mark, Wakes};

/// Cells along each side of a window around the player. Matches ripples.wgsl.
const SIDE: u32 = 512;
/// Bodies that push water aside at the same time, and drops that fall into it in the same
/// frame. Match ripples.wgsl.
pub const BODIES: usize = 24;
const DROPS: usize = 48;
/// Versions of the picture, each half as large as the one before.
const LEVELS: u32 = 5;
/// Seconds until the water is calm again after the last body has moved in it.
const CALMS: (f32, f32) = (14.0, 24.0);
/// The longest time that one step covers, in seconds.
const LONGEST: f32 = 0.1;
/// Cars and boats that move more slowly than this, in metres a second, let the water sleep.
const STILL: f32 = 0.3;

/// Who pushes the water aside. That says how fine the waves are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum By {
    #[default]
    Somebody,
    Car,
    Boat,
}

/// What the water around somebody, a car or a boat is like.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grain {
    /// How wide the cells of the window are, in metres.
    cell: f32,
    /// How steep the water gets before it breaks, and from where on its crests are white.
    steepest: f32,
    whitens: f32,
    /// How many times stronger gravity is than it should be. Waves are faster with it, and those
    /// of a boat spread further to its sides.
    pull: f32,
    /// How much more water a body pushes aside than it should, how much wider it does that, and
    /// over how many cells to each side at least.
    push: f32,
    wide: f32,
    least: f32,
    /// How easily the water gets white.
    froth: f32,
}

impl By {
    fn grain(self) -> Grain {
        match self {
            // What people do to the water is small and round, or it looks torn.
            Self::Somebody => Grain { cell: 0.045, steepest: 0.45, whitens: 0.42, pull: 1.0, push: 0.6, wide: 1.0, least: 2.4, froth: 0.2 },
            Self::Car => Grain { cell: 0.1, steepest: 0.95, whitens: 0.50, pull: 1.0, push: 1.0, wide: 1.0, least: 1.3, froth: 1.0 },
            Self::Boat => Grain { cell: 0.2, steepest: 0.85, whitens: 0.30, pull: 2.2, push: 1.7, wide: 1.35, least: 1.3, froth: 0.15 },
        }
    }
}

/// Something in the water, seen from above: a box whose lower side may lean.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dip {
    /// The same number for the same body in every frame.
    pub key: u32,
    pub by: By,
    pub middle: Vec2,
    /// Along its length, one metre long.
    pub way: Vec2,
    /// Half its length and width.
    pub half: Vec2,
    /// How deep its middle reaches below the surface, in metres.
    pub depth: f32,
    /// How much deeper it gets with every metre along its length and to its right.
    pub lean: Vec2,
    /// Its own height, which is the most that can be in the water.
    pub most: f32,
    /// How white the water is that it leaves behind once it is fast, from 0 to 1. A part of
    /// somebody makes the water white where it is.
    pub churns: f32,
    /// How far to the right of its middle a propeller stirs up the water behind it, in metres.
    pub motor: Option<f32>,
}

/// What happens to the water around the player in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stir<'a> {
    /// The middle of the window for the waves of cars and boats, and of the one for those of people.
    pub around: Vec2,
    pub close: Vec2,
    /// How deep the water is there, and which way it flows, in metres a second.
    pub bed: f32,
    pub current: Vec2,
    pub bodies: &'a [Dip],
    /// Whether the player steers a boat, whose waves are long.
    pub sails: bool,
    /// Since the frame before.
    pub seconds: f32,
}

/// Matches `Body` in ripples.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Body {
    middle: Vec2,
    way: Vec2,
    half: Vec2,
    lean: Vec2,
    depth: f32,
    most: f32,
    edge: f32,
    speed: f32,
    churns: f32,
    _pad: [f32; 3],
}

/// Matches `Now` in ripples.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Now {
    middle: Vec2,
    current: Vec2,
    cell: f32,
    bed: f32,
    seconds: f32,
    count: u32,
    low: Vec2,
    high: Vec2,
    white_low: Vec2,
    white_high: Vec2,
    known: f32,
    flees: f32,
    marks: u32,
    steepest: f32,
    whitens: f32,
    pull: f32,
    froth: f32,
    clock: f32,
    bodies: [[Body; 2]; BODIES],
    tracks: [Mark; MARKS],
    drops: [Vec4; DROPS],
}

/// The pipelines that both windows go through.
struct Steps {
    /// In this order, with the drops before the last one.
    each: [wgpu::ComputePipeline; 5],
    halve: wgpu::ComputePipeline,
}

/// Water around the player that waves are worked out for.
struct Window {
    grain: Grain,
    /// Height, slopes and foam. Two take turns: one is read while the other is written.
    maps: [wgpu::TextureView; 2],
    latest: usize,
    now: wgpu::Buffer,
    still: wgpu::Buffer,
    /// For writing each of the two.
    groups: [wgpu::BindGroup; 2],
    halves: [Vec<wgpu::BindGroup>; 2],
    /// The bodies as they were in the frame before.
    before: Vec<Dip>,
    around: Vec2,
    /// Whether there is water in the window that the next step carries on.
    known: bool,
    /// Seconds since anything moved in the water, or nothing while it is still.
    quiet: Option<f32>,
    /// Seconds that its water has been moving.
    clock: f32,
}

/// A drop on its way down: where it is going to fall into the water, how wide it is and how
/// deep a hollow it makes, and in how many seconds.
struct Falls {
    drop: Vec4,
    left: f32,
}

pub struct Ripples {
    steps: Steps,
    /// For people, and for cars and boats.
    windows: [Window; 2],
    wakes: Wakes,
    falling: Vec<Falls>,
    /// Which way the last drop flew, as a share of a full turn.
    landed: f32,
}

impl Dip {
    /// As the water of a window feels it. What is narrow hardly moves the surface, however deep
    /// it reaches, because the water gives way below, too.
    fn body(&self, grain: Grain, speed: f32) -> Body {
        let cell = grain.cell;
        let own = self.half * vec2(1.0, grain.wide);
        let least = grain.least * cell;
        let half = own.max(Vec2::splat(least));
        let narrow = self.half.min_element().max(0.01);
        let share = grain.push * (own.x * own.y) / (half.x * half.y);
        let felt = share * self.depth.max(0.0) / (1.0 + self.depth.max(0.0) / (1.5 * narrow));
        let scale = if self.depth > 0.0 { felt / self.depth } else { 0.0 };
        Body {
            middle: self.middle,
            way: self.way,
            half,
            lean: self.lean * scale,
            depth: felt,
            most: self.most * scale,
            edge: (0.6 * half.min_element()).clamp(least, 0.4_f32.max(least)),
            speed,
            churns: if self.by == By::Somebody { self.churns } else { 0.0 },
            _pad: [0.0; 3],
        }
    }

    /// Whether it does anything to the water that one would see, `was` a frame ago.
    fn stirs(&self, was: Option<&Self>, current: Vec2, seconds: f32) -> bool {
        if self.by == By::Somebody {
            return self.depth > 0.0;
        }
        was.is_some_and(|was| was.depth.max(self.depth) > 0.0 && ((self.middle - was.middle) / seconds - current).length() > STILL)
    }
}

/// Where the fastest drops of a spray come down on the water, and after how many seconds. They fly
/// as in splash.wgsl.
fn lands(spray: &Spray) -> Option<(Vec3, f32)> {
    const STEP: f32 = 1.0 / 30.0;
    const DRAG: f32 = 1.0;
    let drag = DRAG;
    let fall = Vec3::Y * (-9.81 / drag);
    (1..(spray.lasts / STEP) as u32).map(|it| it as f32 * STEP).find_map(|time| {
        let place = spray.place + fall * time + (spray.velocity - fall) * ((1.0 - (-drag * time).exp()) / drag);
        (place.y < spray.level).then_some((place, time))
    })
}

impl Window {
    fn new(device: &wgpu::Device, layouts: [&wgpu::BindGroupLayout; 2], sampler: &wgpu::Sampler, field: &wgpu::Buffer) -> Self {
        let textures = ["ripples", "ripples, other"].map(|label| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
                mip_level_count: LEVELS,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        });
        let level = |texture: &wgpu::Texture, level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let now = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ripples now"),
            size: size_of::<Now>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let still = cells(device, "ripples");
        use wgpu::BindingResource::{Sampler, TextureView};
        let groups = [0, 1].map(|written: usize| {
            let resources = [
                now.as_entire_binding(),
                still.as_entire_binding(),
                field.as_entire_binding(),
                TextureView(&level(&textures[1 - written], 0)),
                Sampler(sampler),
                TextureView(&level(&textures[written], 0)),
            ];
            let entries: Vec<_> = resources
                .into_iter()
                .zip(0..)
                .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ripples"),
                layout: layouts[0],
                entries: &entries,
            })
        });
        let halves = [0, 1].map(|written: usize| {
            (1..LEVELS)
                .map(|coarser| {
                    let texture = &textures[written];
                    device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("halve ripples"),
                        layout: layouts[1],
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 6,
                                resource: TextureView(&level(texture, coarser - 1)),
                            },
                            wgpu::BindGroupEntry { binding: 7, resource: TextureView(&level(texture, coarser)) },
                        ],
                    })
                })
                .collect()
        });
        Self {
            grain: By::Somebody.grain(),
            maps: [0, 1].map(|index: usize| textures[index].create_view(&Default::default())),
            latest: 0,
            now,
            still,
            groups,
            halves,
            before: Vec::new(),
            around: Vec2::ZERO,
            known: false,
            quiet: None,
            clock: 0.0,
        }
    }

    /// See [`Ripples::windows`].
    fn frame(&self) -> Vec4 {
        let Some(quiet) = self.quiet else { return Vec4::ZERO };
        let wide = self.grain.cell * SIDE as f32;
        let corner = self.around - 0.5 * wide;
        let shown = 1.0 - ((quiet - CALMS.0) / (CALMS.1 - CALMS.0)).clamp(0.0, 1.0);
        Vec4::new(corner.x, corner.y, wide, shown)
    }

    fn settle(&mut self) {
        self.quiet = None;
        self.known = false;
        self.before.clear();
    }

    /// Moves its water on by a frame, for those who are in it. Costs nothing while nothing moves in it.
    fn stir(
        &mut self,
        (gpu, encoder): (&Gpu, &mut wgpu::CommandEncoder),
        steps: &Steps,
        (stir, around, by): (&Stir<'_>, Vec2, By),
        bodies: Vec<Dip>,
        drops: &[Vec4],
        wakes: Option<&Wakes>,
    ) {
        let seconds = stir.seconds.clamp(0.0, LONGEST);
        if seconds == 0.0 {
            return;
        }
        let before = |key: u32| self.before.iter().find(|it| it.key == key);
        let stirred = bodies.iter().any(|it| it.stirs(before(it.key), stir.current, seconds));
        self.quiet = match self.quiet {
            _ if stirred => Some(0.0),
            Some(quiet) if quiet + seconds < CALMS.1 => Some(quiet + seconds),
            _ => None,
        };
        if self.quiet.is_none() {
            self.known = false;
            self.before = bodies;
            return;
        }
        // In another place, or in cells of another size, there is other water.
        let grain = by.grain();
        let gone = self.around.distance(around) > 0.25 * grain.cell * SIDE as f32 || self.grain != grain;
        self.grain = grain;
        if gone || !self.known {
            encoder.clear_buffer(&self.still, 0, None);
            self.known = false;
        }
        self.clock = if self.known { (self.clock + seconds) % 1000.0 } else { 0.0 };
        let flees = if self.known { self.around.distance(around) / seconds } else { 0.0 };
        self.around = around;

        let (tracks, marks, white) = wakes.map_or(([Mark::default(); MARKS], 0, (Vec2::ZERO, Vec2::ZERO)), Wakes::marks);
        let mut now = Now {
            middle: around,
            current: stir.current,
            cell: grain.cell,
            bed: stir.bed.max(0.08),
            seconds,
            count: 0,
            low: Vec2::MAX,
            high: Vec2::MIN,
            white_low: white.0,
            white_high: white.1,
            known: f32::from(self.known),
            flees,
            marks,
            steepest: grain.steepest,
            whitens: grain.whitens,
            pull: grain.pull,
            froth: grain.froth,
            clock: self.clock,
            bodies: Zeroable::zeroed(),
            tracks,
            drops: Zeroable::zeroed(),
        };
        let mut add = |was: &Dip, is: &Dip| {
            if now.count as usize == BODIES || (was.depth <= 0.0 && is.depth <= 0.0) {
                return;
            }
            let speed = ((is.middle - was.middle) / seconds - stir.current).length();
            let pair = [was.body(grain, speed), is.body(grain, speed)];
            for body in pair {
                let reach = Vec2::splat(body.half.length() + stir.current.length() * seconds + 2.0 * grain.cell);
                now.low = now.low.min(body.middle - reach);
                now.high = now.high.max(body.middle + reach);
            }
            now.bodies[now.count as usize] = pair;
            now.count += 1;
        };
        // What was not in the water before has just fallen into it, and what is not there any more
        // was lifted out. Only boats are always there: they have come closer, or are too far away now.
        let out = |it: &Dip| if it.by == By::Boat { *it } else { Dip { depth: 0.0, ..*it } };
        for is in &bodies {
            add(before(is.key).unwrap_or(&out(is)), is);
        }
        for was in self.before.iter().filter(|was| !bodies.iter().any(|it| it.key == was.key)) {
            add(was, &out(was));
        }
        self.before = bodies;
        let falling = drops.len().min(DROPS);
        now.drops[..falling].copy_from_slice(&drops[..falling]);
        gpu.queue.write_buffer(&self.now, 0, bytemuck::bytes_of(&now));

        let next = 1 - self.latest;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("ripples"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, &self.groups[next], &[]);
        let lines = SIDE / 2;
        let sizes = [(lines, 1), (lines + 1, 1), (lines, 1), (falling as u32, 1), (SIDE / 8, SIDE / 8)];
        for (pipeline, groups) in steps.each.iter().zip(sizes).filter(|it| it.1.0 > 0) {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(groups.0, groups.1, 1);
        }
        pass.set_pipeline(&steps.halve);
        for (group, level) in self.halves[next].iter().zip(1_u32..) {
            let groups = (SIDE >> level).div_ceil(8);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(groups, groups, 1);
        }
        self.latest = next;
        self.known = true;
    }
}

/// Two numbers for every cell of a window.
fn cells(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: u64::from(SIDE * SIDE) * size_of::<Vec2>() as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Ripples {
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ripples"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ripples"),
            source: wgpu::ShaderSource::Wgsl(wgsl!("shaders/noise.wgsl", "shaders/wake.wgsl", "shaders/ripples.wgsl").into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let kept = wgpu::BufferBindingType::Storage { read_only: false };
        let read = |filterable| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let written = wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba16Float,
            view_dimension: wgpu::TextureViewDimension::D2,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ripples"),
            entries: &[
                entry(0, buffer(wgpu::BufferBindingType::Uniform)),
                entry(1, buffer(kept)),
                entry(2, buffer(kept)),
                entry(3, read(true)),
                entry(4, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(5, written),
            ],
        });
        let halving = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("halve ripples"),
            entries: &[entry(6, read(false)), entry(7, written)],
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
        // Both windows are worked out one after the other.
        let field = cells(device, "ripples on their way");
        Self {
            steps: Steps {
                each: ["rows_apart", "columns", "rows_together", "drip", "show"].map(|it| pipeline(it, &layout)),
                halve: pipeline("halve", &halving),
            },
            windows: [0, 1].map(|_| Window::new(device, [&layout, &halving], &sampler, &field)),
            wakes: Wakes::default(),
            falling: Vec::new(),
            landed: 0.0,
        }
    }

    /// What the water reads of both windows: height, slopes and foam of every cell.
    pub fn maps(&self) -> [&wgpu::TextureView; 2] {
        [0, 1].map(|index: usize| &self.windows[index].maps[self.windows[index].latest])
    }

    /// Where those lie: the north-western corner of each, its width in metres, and how
    /// much of it to show, from 0 to 1. Matches `Water` in water_engine.wgsl.
    pub fn windows(&self) -> [Vec4; 2] {
        [0, 1].map(|index: usize| self.windows[index].frame())
    }

    /// Smooths the water at once, as if nothing had ever touched it.
    pub fn settle(&mut self) {
        self.windows.iter_mut().for_each(Window::settle);
        self.wakes.clear();
        self.falling.clear();
    }

    /// Drops that have just been thrown make rings where they come down close to somebody.
    pub fn fall(&mut self, sprays: &[Spray]) {
        const HEAVY: f32 = 0.3;
        let close = &self.windows[0];
        if close.quiet.is_none() {
            return;
        }
        let water = sprays.iter().filter(|it| it.stuff == 0 && it.fine < HEAVY);
        let mut landed = self.landed;
        for it in water {
            let Some((place, left)) = lands(it) else { continue };
            let wide = (0.45 * it.size).clamp(1.4 * close.grain.cell, 0.16);
            // Its drops come down one behind the other, and some beside that.
            let from = vec2(it.place.x, it.place.z);
            for share in [0.45, 0.7, 1.0] {
                landed = (landed + 0.618_034).fract();
                let aside = Vec2::from_angle(std::f32::consts::TAU * landed) * (0.03 + 0.12 * it.velocity.length() * left);
                let at = from.lerp(vec2(place.x, place.z), share) + aside * landed;
                if at.distance(close.around) < 0.4 * close.grain.cell * SIDE as f32 {
                    self.falling.push(Falls { drop: at.extend(wide).extend(0.35 * wide), left: left * (0.4 + 0.6 * share) });
                }
            }
        }
        self.landed = landed;
    }

    /// Moves the water on. Costs nothing while nothing moves in it.
    pub fn stir(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, stir: &Stir<'_>) {
        let (people, hulls): (Vec<Dip>, Vec<Dip>) = stir.bodies.iter().copied().partition(|it| it.by == By::Somebody);
        if stir.seconds > 0.0 {
            self.wakes.go_on(&hulls, stir.current, stir.seconds.min(LONGEST));
        }
        let mut drops = Vec::new();
        self.falling.retain_mut(|it| {
            it.left -= stir.seconds;
            if it.left <= 0.0 {
                drops.push(it.drop);
            }
            it.left > 0.0
        });
        let [close, wide] = &mut self.windows;
        close.stir((gpu, encoder), &self.steps, (stir, stir.close, By::Somebody), people, &drops, None);
        // The long waves of a boat stay until they have died down.
        let sails = stir.sails || (wide.quiet.is_some() && wide.grain == By::Boat.grain());
        let by = if sails { By::Boat } else { By::Car };
        wide.stir((gpu, encoder), &self.steps, (stir, stir.around, by), hulls, &[], Some(&self.wakes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec3;

    /// A body that is narrow or lies on the surface has to push less water than a
    /// broad one that reaches deep.
    #[test]
    fn broad_bodies_push_more_water() {
        let car = Dip { half: vec2(1.8, 0.8), way: Vec2::X, depth: 0.45, most: 0.6, ..Dip::default() };
        let leg = Dip { half: vec2(0.07, 0.07), ..car };
        let volume = |it: &Dip| {
            let body = it.body(By::Car.grain(), 0.0);
            body.depth * body.half.x * body.half.y
        };
        assert!(volume(&car) > 100.0 * volume(&leg));
        assert!(car.body(By::Car.grain(), 0.0).depth < car.depth);
        assert_eq!(Dip { depth: 0.0, ..car }.body(By::Car.grain(), 0.0).depth, 0.0);
    }

    /// Boats at anchor let the water sleep, and somebody who stands in it does not.
    #[test]
    fn what_lies_still_does_not_stir_the_water() {
        let boat = Dip { by: By::Boat, half: vec2(2.0, 0.8), way: Vec2::X, depth: 0.3, most: 0.8, ..Dip::default() };
        let moved = Dip { middle: vec2(0.1, 0.0), ..boat };
        assert!(!boat.stirs(None, Vec2::ZERO, 0.02) && !boat.stirs(Some(&boat), Vec2::ZERO, 0.02));
        assert!(moved.stirs(Some(&boat), Vec2::ZERO, 0.02));
        // It drifts with the river.
        assert!(!moved.stirs(Some(&boat), vec2(5.0, 0.0), 0.02));
        assert!(Dip { by: By::Somebody, ..boat }.stirs(None, Vec2::ZERO, 0.02));
    }

    #[test]
    fn drops_come_down_where_they_fly() {
        let drop = Spray { place: vec3(0.0, 0.1, 0.0), velocity: vec3(2.0, 4.0, 0.0), size: 0.2, lasts: 2.0, level: 0.0, ..Spray::default() };
        let (place, time) = lands(&drop).expect("it comes down");
        assert!((0.6..1.0).contains(&time), "after {time} s");
        assert!((0.9..2.0).contains(&place.x) && place.y.abs() < 0.2, "at {place}");
        assert!(lands(&Spray { lasts: 0.3, ..drop }).is_none(), "it is gone before that");
    }
}
