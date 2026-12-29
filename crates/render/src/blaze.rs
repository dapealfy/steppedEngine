//! What burns: flames that lick upwards, the smoke above them, embers, explosions, and the black
//! marks that those leave on the ground. Everything but the marks is made of soft pictures that
//! face the camera. The CPU knows where each of them is at any moment, and hands them over from the
//! furthest to the closest, so that they cover each other as they should. See blaze.wgsl, and
//! blaze/blast.rs for all that belongs to an explosion.

mod bend;
mod blast;

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4, vec2, vec3, vec4};
use studio_assets::blaze::{BlazeIndex, ROWS};
use studio_assets::{Format, Pack};
use studio_core::{Gpu, Wind};
use wgpu::util::DeviceExt;

use crate::Camera;
use crate::frame::Volume;
use crate::heavens::share;
use crate::marks;
use crate::plants::Targets;
use crate::surfaces::upload;

/// So many puffs of smoke are in the air at most. The oldest make room for new ones.
const PUFFS: usize = 420;
/// Smoke is thick, and houses stand in its way: it goes with this share of the wind.
const TAKEN: f32 = 0.56;
/// So many puffs leave a car that is all in flames in a second.
const OFTEN: f32 = 9.0;
/// How many pictures there are of a ball of fire, and of flames, of which so many follow each other in
/// a second for some that are as high as these, in metres.
const PICTURES: f32 = (ROWS * ROWS) as f32;
const FLICKERS: f32 = 30.0;
const TALL: f32 = 2.2;

/// Something that burns or smokes in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flame {
    /// The same number for the same thing in every frame.
    pub key: u32,
    /// The middle of what burns, and how far it reaches from there both ways.
    pub place: Vec3,
    pub along: Vec3,
    pub across: Vec3,
    pub velocity: Vec3,
    /// How high the flames are, how much smoke there is, and how black that is, from 0 to 1, or a
    /// little more for the highest flames. And how much of a tower the smoke becomes.
    pub high: f32,
    pub smoke: f32,
    pub dark: f32,
    pub tall: f32,
}

/// Something that has exploded so many seconds ago.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub key: u32,
    pub place: Vec3,
    /// The ground right below it, and which way that points up.
    pub ground: Vec3,
    pub up: Vec3,
    /// How large a ball of fire it has of its own, compared to one that explodes by itself.
    pub ball: f32,
    /// 1 for that of a car.
    pub strong: f32,
    pub since: f32,
    /// How many others had exploded right before it. The later ones throw out less.
    pub link: u32,
}

/// A black mark on the ground, how far it reaches in metres, and what sets it apart from others,
/// from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scorch {
    pub place: Vec3,
    pub reach: f32,
    pub luck: f32,
}

/// Something that glows and flies on its own: where, how fast in metres a second, how thick, how hot, and how much of it is
/// there, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    pub place: Vec3,
    pub velocity: Vec3,
    pub wide: f32,
    pub hot: f32,
    pub there: f32,
}

impl Spark {
    /// The faster it is, the longer is the line that one sees.
    fn sprite(&self) -> Sprite {
        let along = self.velocity * 0.011;
        let along = if along.length() < self.wide { Vec3::Y * self.wide } else { along };
        Sprite { place: self.place, wide: self.wide, along, kind: EMBER, look: vec4(self.there, 0.0, self.hot, 0.0) }
    }
}

/// What a picture shows, below zero as in a mirror. There are two kinds of flames. Matches blaze.wgsl.
const FIRE: f32 = 1.0;
const FIRE_TOO: f32 = 2.0;
const SMOKE: f32 = 3.0;
const EMBER: f32 = 4.0;
const FLASH: f32 = 5.0;
/// A whole explosion, and with one more the same seen from another side.
const BURST: f32 = 6.0;
/// A black splinter.
const CHIP: f32 = 8.0;

/// One of the pictures. Matches `Sprite` in blaze.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Sprite {
    place: Vec3,
    /// Half of its width, in metres.
    wide: f32,
    /// Which way its long side points, half as long as that is.
    along: Vec3,
    kind: f32,
    /// How much of it is there, how black its smoke is, and how hot it is, from 0 to 1, and which of
    /// its pictures it shows. Between two of them it shows some of both. What is no smoke has another
    /// use for the second one: see blast.rs.
    look: Vec4,
}

/// Matches `Mark` in blaze.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Mark {
    place: Vec3,
    reach: f32,
    luck: Vec4,
}

/// Smoke on its way.
#[derive(Clone, Copy, Debug)]
struct Puff {
    born: f32,
    lasts: f32,
    place: Vec3,
    velocity: Vec3,
    /// How fast it rises, compared to the smoke of an engine.
    rises: f32,
    size: f32,
    dark: f32,
    /// How much it still glows from the flames below it.
    hot: f32,
    thick: f32,
    luck: f32,
}

/// A number from 0 to 1 that is always the same for the same two.
fn luck(one: u32, two: u32) -> f32 {
    let mut it = one.wrapping_mul(0x9e37_79b9) ^ two.wrapping_mul(0x85eb_ca6b);
    it = (it ^ it >> 15).wrapping_mul(0x2c1b_3c6d);
    it = (it ^ it >> 12).wrapping_mul(0x297a_2d39);
    ((it ^ it >> 15) >> 8) as f32 / 16_777_216.0
}

/// How fast smoke goes at a place and a time, in metres a second.
fn blows(place: Vec3, time: f32) -> Vec3 {
    let velocity = TAKEN * Wind::at(time, 0.0).velocity(vec2(place.x, place.z));
    vec3(velocity.x, 0.0, velocity.y)
}

/// How far the wind has taken along what left a place at one time until another. What leaves in a gust gets
/// further.
fn taken(place: Vec3, from: f32, to: f32) -> Vec3 {
    let then = Wind::at(from, 0.0);
    let way = TAKEN * then.here(vec2(place.x, place.z)) / then.speed * Wind::at(to, 0.0).since(&then);
    vec3(way.x, 0.0, way.y)
}

/// Which share of that way something has come along after so many seconds, if it takes a while until it goes as
/// fast as the wind: the longer, the smaller `soon` is.
fn along(soon: f32, since: f32) -> f32 {
    let since = (soon * since).max(1e-3);
    1.0 - (1.0 - (-since).exp()) / since
}

impl Puff {
    /// Where it is, how large, and what one sees of it at a time, unless it is gone.
    fn at(&self, time: f32) -> Option<Sprite> {
        let since = time - self.born;
        let age = since / self.lasts;
        if !(0.0..1.0).contains(&age) {
            return None;
        }
        // It loses its own way soon, and the wind takes it along. It rises as long as it is warm.
        let left = (-1.5 * since).exp();
        let drifts = taken(self.place, self.born, time) * along(0.7, since);
        let rises = Vec3::Y * self.rises * (0.75 * since + 1.1 * (1.0 - (-0.8 * since).exp()));
        let curls = vec3((1.3 * since + 40.0 * self.luck).sin(), 0.0, (1.1 * since + 71.0 * self.luck).cos()) * 0.16 * since;
        let place = self.place + self.velocity * ((1.0 - left) / 1.5) + drifts + rises + curls;
        let wide = self.size * (0.60 + 2.7 * age.powf(0.65));
        let turn = TAU * self.luck + (self.luck - 0.5) * 0.9 * since;
        let there = share(0.0, (0.09 * self.lasts).min(0.3), since) * (1.0 - age).powf(1.25) * self.thick;
        // Some of them are seen in a mirror, so that they look like others.
        let kind = if (self.luck * 64.0).fract() < 0.5 { SMOKE } else { -SMOKE };
        // Smoke is what a ball of fire has become after a while.
        let picture = PICTURES * (0.42 + 0.56 * age);
        Some(Sprite { place, wide, along: turned(turn, wide), kind, look: vec4(there, self.dark, self.hot * (-3.2 * since).exp(), picture) })
    }
}

/// How something is turned that faces the camera, by so many radians, which is so large.
fn turned(turn: f32, wide: f32) -> Vec3 {
    vec3(turn.sin(), turn.cos(), 0.0) * wide
}

/// The flames of one fire at a time: some of them stand on what burns, each with a flicker of its own.
/// After a few seconds one goes out softly and comes again somewhere else.
fn tongues(it: &Flame, time: f32, sprites: &mut Vec<Sprite>) {
    if it.high <= 0.004 {
        return;
    }
    let reach = it.along.length() + it.across.length();
    let wide = reach.clamp(0.2, 2.0);
    // What burns on something small does not stand higher than that lets it, and a fire goes out softly.
    let least = 0.35 * (reach / 0.4).clamp(0.4, 1.0);
    let lives = share(0.004, 0.05, it.high);
    let count = 4 + (5.0 * wide * it.high.min(1.0).sqrt()) as u32;
    let leans = (Vec3::Y + 0.13 * blows(it.place, time) - 0.07 * it.velocity).normalize_or(Vec3::Y);
    for index in 0..count {
        let own = it.key * 64 + index;
        let lasts = 3.0 + 2.6 * luck(own, 1);
        let turns = time / lasts + 7.0 * luck(own, 2);
        let (cycle, age) = (turns.floor() as i32 as u32, turns.fract());
        let some = |number: u32| luck(own ^ cycle.wrapping_mul(0x01f1_2bb5), number);
        let from = it.place + it.along * (1.8 * some(3) - 0.9) + it.across * (1.8 * some(4) - 0.9);
        let high = (least + 1.75 * it.high) * (0.62 + 0.76 * some(5));
        let there = lives * share(0.0, 0.14, age) * (1.0 - share(0.84, 1.0, age));
        let kind = if some(6) < 0.5 { FIRE } else { FIRE_TOO } * if some(7) < 0.5 { 1.0 } else { -1.0 };
        // Large flames flicker more slowly than small ones.
        let picture = time * FLICKERS * (TALL / high).sqrt().clamp(0.8, 1.7) + PICTURES * some(8);
        sprites.push(Sprite {
            // The gas in the pictures begins to burn a little above their lower edge.
            place: from + leans * high * (0.5 - 0.075),
            wide: high * (0.29 + 0.09 * some(9)),
            along: leans * 0.5 * high,
            kind,
            look: vec4(there, 0.0, 0.80 + 0.24 * it.high, picture.rem_euclid(PICTURES)),
        });
    }
}

/// Glowing flakes that whirl up out of a fire.
fn embers(it: &Flame, time: f32, sprites: &mut Vec<Sprite>) {
    let count = (14.0 * it.high) as u32;
    let blows = blows(it.place, time);
    for index in 0..count {
        let own = it.key * 64 + index + 0x4000_0000;
        let lasts = 1.1 + 1.3 * luck(own, 1);
        let turns = time / lasts + 5.0 * luck(own, 2);
        let (cycle, age) = (turns.floor() as i32 as u32, turns.fract());
        let some = |number: u32| luck(own ^ cycle.wrapping_mul(0x01f1_2bb5), number);
        let since = age * lasts;
        let from = it.place + it.along * (2.0 * some(3) - 1.0) + it.across * (2.0 * some(4) - 1.0);
        let whirl = |fast: f32, from: f32| (fast * since + TAU * from).sin() - (TAU * from).sin();
        let up = (1.5 + 1.9 * some(5)) * since;
        let aside = vec3(whirl(4.0 + 3.0 * some(6), some(7)), 0.0, whirl(3.5 + 3.0 * some(8), some(9))) * 0.16;
        let place = from + Vec3::Y * up + 0.55 * blows * since * age + aside;
        let velocity = Vec3::Y * (1.5 + 1.9 * some(5)) + 0.8 * blows * age;
        let there = share(0.0, 0.08, age) * (1.0 - share(0.55, 1.0, age)) * (0.55 + 0.45 * (31.0 * time + 40.0 * some(9)).sin());
        sprites.push(Sprite {
            place,
            wide: 0.006 + 0.007 * some(10),
            along: velocity * 0.011,
            kind: EMBER,
            look: vec4(there.max(0.0), 0.0, 1.0 - 0.6 * age, 0.0),
        });
    }
}

/// Which picture of an explosion is that of so many seconds after its beginning, how far it reaches then,
/// and how high its middle is, in metres.
fn grown(course: &[[f32; 3]], since: f32) -> [f32; 3] {
    let next = course.partition_point(|it| it[0] < since).min(course.len() - 1);
    let [before, after] = [course[next.saturating_sub(1)], course[next]];
    let part = ((since - before[0]) / (after[0] - before[0]).max(1e-4)).clamp(0.0, 1.0);
    let mix = |it: usize| before[it] + (after[it] - before[it]) * part;
    [next.saturating_sub(1) as f32 + part, mix(1), mix(2)]
}

/// How an explosion grows about, for as long as nobody has told that: see `BlazeIndex`.
fn simply() -> Vec<[f32; 3]> {
    (0..ROWS * ROWS).map(|it| it as f32 / (PICTURES - 1.0)).map(|it| [4.0 * it.powi(2), 2.0 + 5.0 * it, 1.6 + 5.0 * it]).collect()
}

/// The pictures that the shader looks at.
struct Pictures {
    /// Balls of fire and flames.
    sheets: wgpu::TextureView,
    /// Whole explosions, from two sides, and how far each of their pixels moves until the next picture.
    bursts: wgpu::TextureView,
    moves: wgpu::TextureView,
    /// How such an explosion goes on: see `BlazeIndex`.
    course: Vec<[f32; 3]>,
}

/// Soft round spots, for as long as there are no pictures of fire.
fn plain(gpu: &Gpu) -> Pictures {
    const SIDE: usize = 8;
    let side = SIDE * ROWS;
    let spot = |index: usize| {
        let on = |at: usize| (at % SIDE) as f32 / (0.5 * SIDE as f32 - 0.5) - 1.0;
        let away = on(index % side).hypot(on(index / side % side));
        (255.0 * (1.0 - share(0.2, 0.95, away))) as u8
    };
    let made = |layers: u32, texel: &dyn Fn(usize) -> u8| {
        let texels: Vec<u8> = (0..layers as usize * side * side).flat_map(|index| [texel(index); 4]).collect();
        let size = wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: layers };
        let about = wgpu::TextureDescriptor { size, ..sheets(1, wgpu::TextureFormat::Rgba8Unorm) };
        seen(&gpu.device.create_texture_with_data(&gpu.queue, &about, wgpu::util::TextureDataOrder::LayerMajor, &texels))
    };
    Pictures { sheets: made(3, &spot), bursts: made(4, &spot), moves: made(2, &|_| 128), course: simply() }
}

/// What a texture is like that holds the sheets.
fn sheets(levels: u32, format: wgpu::TextureFormat) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("fire"),
        size: wgpu::Extent3d::default(),
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }
}

fn seen(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}

pub struct Blazes {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    scorched: wgpu::RenderPipeline,
    list: wgpu::Buffer,
    marks: wgpu::Buffer,
    pictures: Pictures,
    /// The light that they bend, for output.wgsl.
    pub bends: wgpu::Buffer,
    smooth: wgpu::Sampler,
    flames: Vec<Flame>,
    blasts: Vec<Blast>,
    sparks: Vec<Spark>,
    /// A box around each of the marks.
    reaches: Vec<(Vec3, Vec3)>,
    puffs: Vec<Puff>,
    /// How much smoke each fire still owes, less than one puff, and when it burnt last.
    owes: HashMap<u32, (f32, f32)>,
    time: f32,
    count: u32,
    shown: u32,
}

impl Blazes {
    /// The layouts are those of the frame, the maps of the terrain and the light.
    pub fn new(gpu: &Gpu, [frame, terrain, light]: [&wgpu::BindGroupLayout; 3], targets: &Targets<'_>) -> Self {
        let device = &gpu.device;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None };
        let list = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None };
        let depth = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: true };
        let pictures = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        };
        let smooth = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let entries = [entry(0, list), entry(1, list), entry(2, depth), entry(3, pictures), entry(4, smooth), entry(5, pictures), entry(6, pictures)];
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("fires"), entries: &entries });
        let groups = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fires"),
            bind_group_layouts: &[Some(frame), Some(terrain), Some(light), Some(&layout)],
            immediate_size: 0,
        });
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/marks.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/noise.wgsl",
            "shaders/blaze.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("fires"), source: wgpu::ShaderSource::Wgsl(source.into()) });
        use wgpu::BlendFactor::{Constant, One, OneMinusSrcAlpha, Zero};
        let mixes = |src_factor, dst_factor| wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
        // Fire is added to what is behind it, and smoke covers that. A number that is set for the pass marks
        // both as something that moves by itself, as water does.
        let fire = wgpu::BlendState { color: mixes(One, OneMinusSrcAlpha), alpha: mixes(Constant, One) };
        let soot = wgpu::BlendState { color: mixes(Zero, OneMinusSrcAlpha), alpha: mixes(Zero, One) };
        let pipeline = |[vertex, fragment]: [&str; 2], blend, topology, depth: Option<wgpu::DepthStencilState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&groups),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vertex), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: depth,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: targets.light, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // It fades out in front of what is solid, and only water and what is in front of it hides it.
        let behind = wgpu::DepthStencilState {
            format: targets.depth,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        };
        use wgpu::PrimitiveTopology::{TriangleList, TriangleStrip};
        Self {
            pictures: plain(gpu),
            bends: bend::buffer(gpu),
            smooth: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("fire"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            pipeline: pipeline(["rise", "shade_fire"], fire, TriangleStrip, Some(behind)),
            scorched: pipeline(["lie_scorched", "shade_scorched"], soot, TriangleList, None),
            layout,
            list: buffer::<Sprite>(device, "fire and smoke", 256),
            marks: buffer::<Mark>(device, "marks of fires", 16),
            flames: Vec::new(),
            blasts: Vec::new(),
            sparks: Vec::new(),
            reaches: Vec::new(),
            puffs: Vec::new(),
            owes: HashMap::new(),
            time: 0.0,
            count: 0,
            shown: 0,
        }
    }

    /// Takes in the pictures of fire from the library.
    pub fn load(&mut self, gpu: &Gpu, path: &Path) -> Result<(), String> {
        let mut pack = Pack::<BlazeIndex>::open(path)?;
        let BlazeIndex { side, levels, layers, burst } = pack.about.clone();
        if burst.course.is_empty() {
            return Err(format!("{} has no pictures", path.display()));
        }
        let mut next = 0;
        let mut taken = |[side, levels, layers]: [u32; 3], (format, kept): (Format, wgpu::TextureFormat)| {
            let size = wgpu::Extent3d { width: side, height: side, depth_or_array_layers: layers };
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor { size, ..sheets(levels, kept) });
            for layer in 0..layers {
                upload(gpu, &texture, layer, format, &pack.read(next)?)?;
                next += 1;
            }
            Ok::<_, String>(seen(&texture))
        };
        let numbers = (Format::Numbers, wgpu::TextureFormat::Bc7RgbaUnorm);
        self.pictures = Pictures {
            sheets: taken([side, levels, layers], numbers)?,
            bursts: taken([burst.side, burst.levels, 4], numbers)?,
            moves: taken([burst.moves, 1, 2], (Format::Pair, wgpu::TextureFormat::Bc5RgUnorm))?,
            course: burst.course,
        };
        Ok(())
    }

    /// Replaces what burns, at a time in seconds. Whatever smokes gives off some more of that.
    pub fn set(&mut self, gpu: &Gpu, time: f32, flames: &[Flame], blasts: &[Blast], scorches: &[Scorch]) {
        let passed = time - self.time;
        self.time = time;
        // A clock that jumps has begun anew.
        if !(0.0..0.5).contains(&passed) {
            self.puffs.clear();
            self.owes.clear();
        } else {
            for it in flames.iter().filter(|it| it.smoke > 0.0) {
                self.smoke(it, passed);
            }
        }
        self.puffs.retain(|it| time - it.born < it.lasts);
        let over = self.puffs.len().saturating_sub(PUFFS);
        self.puffs.drain(..over);
        self.owes.retain(|_, it| time - it.1 < 2.0);
        self.flames = flames.to_vec();
        self.blasts = blasts.to_vec();
        let marks: Vec<Mark> = scorches.iter().map(|it| Mark { place: it.place, reach: it.reach, luck: Vec4::splat(it.luck) }).collect();
        self.reaches = scorches.iter().map(|it| (it.place - it.reach, it.place + it.reach)).collect();
        if self.marks.size() < size_of_val(&marks[..]) as u64 {
            self.marks = buffer::<Mark>(&gpu.device, "marks of fires", marks.len().next_power_of_two());
        }
        gpu.queue.write_buffer(&self.marks, 0, bytemuck::cast_slice(&marks));
    }

    /// Replaces the sparks that fly on their own.
    pub fn sparkle(&mut self, sparks: &[Spark]) {
        self.sparks = sparks.to_vec();
    }

    /// Lets something smoke for so many seconds more.
    fn smoke(&mut self, it: &Flame, passed: f32) {
        let owed = &mut self.owes.entry(it.key).or_insert((0.0, self.time)).0;
        // A few large puffs make a tower.
        *owed += passed * OFTEN * (0.35 + 0.65 * it.smoke) * (1.0 - 0.60 * it.tall);
        let due = owed.floor();
        *owed -= due;
        let left = *owed;
        self.owes.insert(it.key, (left, self.time));
        for _ in 0..due as u32 {
            self.count = self.count.wrapping_add(1);
            let own = self.count;
            let some = |number: u32| luck(own, number);
            let from = it.place + it.along * (1.6 * some(1) - 0.8) + it.across * (1.6 * some(2) - 0.8);
            // Out of flames it comes higher up, and faster.
            let high = it.high.min(1.0);
            let place = from + Vec3::Y * (0.10 + 1.05 * it.high * (0.6 + 0.6 * some(3)));
            let wild = vec3(some(4) - 0.5, 0.0, some(5) - 0.5) * 0.7;
            self.puffs.push(Puff {
                born: self.time - passed * some(6),
                lasts: (1.7 + 2.9 * it.smoke) * (0.8 + 0.5 * some(7)) * (1.0 + 0.35 * high) * (1.0 + 1.3 * it.tall),
                place,
                velocity: 0.45 * it.velocity + wild + Vec3::Y * (0.6 + 2.4 * high + 1.6 * it.tall),
                rises: 1.0 + 1.0 * it.tall,
                size: (0.24 + 0.26 * it.smoke + 0.24 * high) * (0.75 + 0.5 * some(8)) * (1.0 + 2.6 * it.tall),
                dark: it.dark,
                hot: 0.45 * high,
                thick: (0.20 + 0.62 * it.smoke) * (0.7 + 0.3 * it.dark) + 0.18 * it.tall,
                luck: some(9),
            });
        }
    }

    pub fn clear(&mut self) {
        self.flames.clear();
        self.blasts.clear();
        self.sparks.clear();
        self.reaches.clear();
        self.puffs.clear();
        self.owes.clear();
    }

    /// Works out where all of it is for a camera, and hands it over.
    pub fn follow(&mut self, gpu: &Gpu, camera: &Camera, visible: &Volume) {
        bend::set(gpu, &self.bends, camera.eye, &self.flames, &self.blasts);
        let mut sprites: Vec<Sprite> = self.puffs.iter().filter_map(|it| it.at(self.time)).collect();
        for it in &self.flames {
            tongues(it, self.time, &mut sprites);
            embers(it, self.time, &mut sprites);
        }
        sprites.extend(self.sparks.iter().map(Spark::sprite));
        let right = camera.forward().cross(Vec3::Y).normalize_or(Vec3::X);
        let screen = [right, right.cross(camera.forward())];
        self.blasts.iter().for_each(|it| blast::explosion(it, self.time, &self.pictures.course, screen, &mut sprites));
        sprites.retain(|it| {
            let reach = it.wide.max(it.along.length());
            it.look.x > 0.003 && visible.touches(it.place - reach, it.place + reach)
        });
        let ahead = camera.forward();
        sprites.sort_unstable_by(|a, b| (b.place - camera.eye).dot(ahead).total_cmp(&(a.place - camera.eye).dot(ahead)));
        self.shown = sprites.len() as u32;
        if self.list.size() < size_of_val(&sprites[..]) as u64 {
            self.list = buffer::<Sprite>(&gpu.device, "fire and smoke", sprites.len().next_power_of_two());
        }
        gpu.queue.write_buffer(&self.list, 0, bytemuck::cast_slice(&sprites));
    }

    fn group(&self, gpu: &Gpu, depth: &wgpu::TextureView) -> wgpu::BindGroup {
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fires"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.list.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.marks.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&self.pictures.sheets) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.smooth) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&self.pictures.bursts) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&self.pictures.moves) },
            ],
        })
    }

    /// Blackens the finished picture of everything solid where something has exploded, in a pass that
    /// draws into it and has the groups of the frame, the terrain and the light bound.
    pub fn scorch(&self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>, depth: &wgpu::TextureView, seen: &Volume) {
        let mut shown = (0..).zip(&self.reaches).filter(|(_, it)| seen.touches(it.0, it.1)).map(|it| it.0).peekable();
        if shown.peek().is_none() {
            return;
        }
        pass.set_pipeline(&self.scorched);
        pass.set_bind_group(3, &self.group(gpu, depth), &[]);
        for instance in shown {
            pass.draw(0..36, instance..instance + 1);
        }
    }

    /// Draws fire and smoke over everything else, in the pass of the water. It may put its own group in
    /// the place of the water's.
    pub fn draw(&self, gpu: &Gpu, pass: &mut wgpu::RenderPass<'_>, depth: &wgpu::TextureView) {
        if self.shown == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_blend_constant(marks::VEIL);
        pass.set_bind_group(3, &self.group(gpu, depth), &[]);
        pass.draw(0..8, 0..self.shown);
    }
}

fn buffer<T>(device: &wgpu::Device, label: &str, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (count.max(1) * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much of the picture fire and smoke cover, without flashes and embers.
    pub fn covered(sprites: &[Sprite]) -> f32 {
        sprites.iter().filter(|it| ![EMBER, FLASH, CHIP].contains(&it.kind.abs())).map(|it| it.look.x * it.wide * it.along.length()).sum()
    }

    /// By how much that changes at most from one frame to the next in so many seconds, as a share of the most.
    pub fn jumps(seconds: f32, at: impl Fn(f32) -> f32) -> f32 {
        let all: Vec<f32> = (0..(60.0 * seconds) as u32).map(|frame| at(frame as f32 / 60.0)).collect();
        let most = all.iter().copied().fold(1e-6, f32::max);
        all.windows(2).map(|it| (it[1] - it[0]).abs() / most).fold(0.0, f32::max)
    }

    #[test]
    fn flames_come_and_go_softly() {
        let flame = |high: f32| Flame { key: 5, place: Vec3::ZERO, along: 0.4 * Vec3::X, across: 0.6 * Vec3::Z, velocity: Vec3::ZERO, high, smoke: 1.0, dark: 1.0, tall: 0.0 };
        let at = |high: f32, time: f32| {
            let mut sprites = Vec::new();
            tongues(&flame(high), time, &mut sprites);
            covered(&sprites)
        };
        assert!(at(0.0, 2.0) == 0.0 && at(0.2, 2.0) < at(1.0, 2.0));
        assert!(jumps(30.0, |time| at(1.0, time)) < 0.08, "{}", jumps(30.0, |time| at(1.0, time)));
    }
}
