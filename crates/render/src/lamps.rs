//! The light of lamps: of streets, buildings and cars, and of whatever else shines at
//! night. The ones close to what the camera sees are sorted into a grid over the ground, so
//! that every pixel only asks the few that reach it. Around each of them, however far away,
//! hangs a little haze. Those that matter most to the picture throw shadows: each of them has
//! a map of what it sees, as the sun has. What stands still in its light is drawn into a map
//! of its own now and then, and what moves on top of a copy of that in every frame: a map in
//! which a car is where it was a frame ago lets its shadow lag behind it, and darkens the car
//! itself in every other frame. See light.wgsl and lamps.wgsl.

use std::f32::consts::FRAC_PI_2;

use bytemuck::{Pod, Zeroable};
use glam::camera::rh;
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3};
use studio_core::{Gpu, Lamp};

use crate::frame::{Cascade, Volume};
use crate::heavens::{Heavens, share};
use crate::plants::Targets;

/// Squares along each side of the grid, and how wide each of them is, in metres.
const SIDE: usize = 64;
const CELL: f32 = 8.0;
/// So many lamps can reach into a square at once.
const ROOM: usize = 16;
/// So many shed light at once. A square knows them by a byte.
const MOST: usize = 255;
/// So much further ahead of the camera than behind it the grid reaches.
const AHEAD: f32 = 150.0;
/// Further away than this nobody sees a lamp.
const LAST: f32 = 6000.0;
/// How far a street lamp reaches, in metres.
const STREET: f32 = 22.0;
/// So many lamps throw shadows at once, each into a map of its own with so many texels a side.
pub const SHADES: usize = 4;
const MAP: u32 = 1024;
/// A lamp has to reach this far for its shadows to be worth a map, in metres.
const CASTS: f32 = 10.0;
/// How wide such a map looks at most, to each side of where the lamp shines, in radians.
const WIDEST: f32 = 1.05;
/// Two lamps that are no further apart share a map, as at the front of a car. It looks from
/// between them, as the one lamp does that stands for both from further away.
const PAIR: f32 = 2.5;
/// Closer to a lamp than this nothing throws a shadow, in metres.
const NEAREST: f32 = 0.4;
/// A lamp that is so close to where one was a frame ago is the same one, in metres.
const MOVES: f32 = 2.0;
/// How much a lamp has to matter to the picture for its shadows to be seen at all.
const LEAST: f32 = 0.5;
/// What stands still in the light of a lamp that does not move is drawn anew only every so
/// many frames, one lamp after the other: leaves sway, and the camera comes closer.
const RESTS: u64 = 4;
/// Around a lamp that moves it is drawn anew in every frame if that lamp matters most, and for
/// the others in every so many.
const TURNS: [u64; SHADES] = [1, 2, 2, 2];

/// Matches `Shining` in light.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Shining {
    place: Vec3,
    reach: f32,
    colour: Vec3,
    /// The cosines of its cone, where it ends and where it is as bright as it gets.
    rim: f32,
    way: Vec3,
    core: f32,
    /// Which of the maps has its shadows, counted from 1, or 0 if it throws none.
    shade: u32,
    _pad: [u32; 3],
}

/// Matches `LampShade` in light.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Shaded {
    matrix: Mat4,
    place: Vec3,
    /// How wide a texel of its map is a metre away from it, in metres.
    texel: f32,
    /// How much of its shadows is there, from 0 to 1, and how far away they end, in metres.
    dark: f32,
    far: f32,
    /// How close to it its map begins, and how far the light comes from around its place, in metres.
    near: f32,
    broad: f32,
}

/// What a square of the grid knows: the numbers of its lamps from 1 on, and then 0.
type Square = [u8; ROOM];

/// Matches `LampField` in light.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Field {
    corner: Vec2,
    cell: f32,
    count: u32,
    squares: [Square; SIDE * SIDE],
    lamps: [Shining; MOST + 1],
    shades: [Shaded; SHADES],
}

/// Matches `Haze` in lamps.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Haze {
    place: Vec4,
    colour: Vec4,
    way: Vec4,
}

/// A lamp that may throw shadows, or two of them side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Caster {
    place: Vec3,
    way: Vec3,
    /// How far to every side of that its map looks, in radians.
    wide: f32,
    reach: f32,
    /// How bright it is.
    power: f32,
    /// How far its light comes from around its place, in metres: 0 for a lamp.
    broad: f32,
    pair: bool,
    /// It sheds light on something that the camera sees.
    seen: bool,
}

impl Caster {
    /// A lamp as one that throws shadows, unless it is too small for that. One that shines all
    /// around is high above what it lights, and throws them on what is below it.
    fn of(lamp: &Lamp) -> Option<Self> {
        let (way, wide) = lamp.cone.unwrap_or((Vec3::NEG_Y, WIDEST));
        let power = lamp.colour.dot(vec3(0.2126, 0.7152, 0.0722));
        (lamp.reach >= CASTS && power > 0.0 && lamp.starts != Lamp::FLASHES).then(|| Self {
            place: lamp.place,
            way,
            wide: (1.15 * wide + 0.05).min(WIDEST),
            reach: lamp.reach,
            power,
            broad: 0.0,
            pair: false,
            seen: false,
        })
    }

    /// Takes in the lamp beside it, if there is one, as the two at the front of a car.
    fn joins(&mut self, other: &Self) -> bool {
        let beside = !self.pair && self.reach == other.reach && self.way.dot(other.way) > 0.98 && self.place.distance(other.place) < PAIR;
        if beside {
            self.place = 0.5 * (self.place + other.place);
            self.power += other.power;
            self.pair = true;
        }
        beside
    }

    /// How much its shadows matter to somebody at `eye` who looks `forward`: bright lamps close by
    /// come first. Those behind matter less the further back they are, but as much as any other
    /// while their light still falls on what is ahead.
    fn matters(&self, [eye, forward]: [Vec3; 2]) -> f32 {
        // Most of what it lights is some way along its light.
        let along = (eye - self.place).dot(self.way).clamp(0.0, (0.5 * self.reach).min(12.0));
        let off = self.place + self.way * along - eye;
        let away = off.length();
        let behind = share(0.2, -0.6, off.dot(forward) / away.max(1.0)) * share(8.0, 20.0, away);
        self.power * (self.reach / STREET).sqrt() / (1.0 + (away / 15.0).powi(2)) * (1.0 - 0.6 * behind)
    }

    /// Where its map looks from, how close to that it begins, and how far away something
    /// can be that throws a shadow in its light: further on there is little of it left.
    fn range(&self) -> (Vec3, f32, f32) {
        (self.place, NEAREST, if self.wide < 0.8 { 0.7 } else { 0.8 } * self.reach)
    }

    /// Turns the world into the picture that its map is.
    fn sees(&self) -> Mat4 {
        let (place, near, far) = self.range();
        let up = if self.way.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
        rh::proj::directx::perspective(2.0 * self.wide, 1.0, near, far) * rh::view::look_to_mat4(place, self.way, up)
    }
}

/// A wall of lamps that sheds the colours of its picture on what is in front of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wall {
    pub middle: Vec3,
    /// Which way it shines.
    pub out: Vec3,
    /// From one of its parts to the next one on the right.
    pub aside: Vec3,
    /// What its parts shed from left to right, as [`Lamp::colour`].
    pub colours: [Vec3; 3],
    /// How bright it is on average. Its shadows must not come and go with its pictures.
    pub power: f32,
}

impl Wall {
    /// How far its light reaches, in metres.
    const REACH: f32 = 38.0;

    /// Its parts as lamps, and what throws the shadows of all of them.
    fn lamps(&self) -> ([Lamp; 3], Caster) {
        // Nothing of it gets behind the wall. Most of what throws shadows in it is below.
        let way = (self.out - Vec3::Y * 0.5).normalize();
        let place = self.middle + self.out * 0.6;
        let lamps = std::array::from_fn(|part| {
            let place = place + self.aside * (part as f32 - 1.0);
            Lamp { cone: Some((self.out, FRAC_PI_2)), starts: Lamp::STEADY, haze: 0.0, ..Lamp::new(place, self.colours[part], Self::REACH) }
        });
        (lamps, Caster { place, way, wide: WIDEST, reach: Self::REACH, power: self.power, broad: 3.0, pair: true, seen: false })
    }
}

/// The casters whose shadows matter most to somebody at a place who looks `forward`, as many as
/// there are maps at most, and how much of the shadows of each is there, from 0 to 1: whoever
/// comes close to losing its map, or matters too little, loses its shadows first.
fn chosen(casters: &[Caster], view: [Vec3; 2]) -> Vec<(usize, f32)> {
    let mut order: Vec<(f32, usize)> = casters.iter().map(|it| it.matters(view)).zip(0..).collect();
    order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let limit = order.get(SHADES).map_or(LEAST, |it| it.0.max(LEAST));
    order.truncate(SHADES);
    order.into_iter().filter(|it| it.0 > limit).map(|(matters, index)| (index, share(limit, 1.5 * limit, matters))).collect()
}

/// What a lamp sees that throws shadows.
pub struct Shade {
    /// Stands in for the cascades of the sun while its map is drawn.
    pub cascade: Cascade,
    volume: Volume,
    /// Which of the maps is its own.
    pub layer: usize,
    place: Vec3,
    pub way: Vec3,
    far: f32,
    /// What stands still in its light is drawn anew in this frame, and not only what moves.
    pub rests: bool,
}

impl Shade {
    /// Whether something in a box may throw a shadow in its light.
    pub fn touches(&self, low: Vec3, high: Vec3) -> bool {
        self.place.distance_squared(self.place.clamp(low, high)) < self.far * self.far && self.volume.touches(low, high)
    }

    pub fn volume(&self) -> &Volume {
        &self.volume
    }

    /// Where its map looks from.
    pub fn looks_from(&self) -> Vec3 {
        self.place
    }
}

/// Whose shadows a map holds: where that lamp was a frame ago.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    place: Vec3,
    way: Vec3,
    reach: f32,
    /// The lamp as it was when what stands still in its light was last drawn, if it ever was:
    /// its map still looks from there.
    shown: Option<Caster>,
}

impl Held {
    fn of(caster: &Caster) -> Self {
        Self { place: caster.place, way: caster.way, reach: caster.reach, shown: None }
    }

    /// Whether a lamp is where this one was.
    fn is(&self, caster: &Caster) -> bool {
        self.place == caster.place && self.way == caster.way && self.reach == caster.reach
    }

    /// Whether a lamp may be this one, a little further on. Those of a car reach less far the
    /// further away it is.
    fn follows(&self, caster: &Caster) -> bool {
        let alike = self.reach.max(caster.reach) < 1.5 * self.reach.min(caster.reach);
        alike && self.way.dot(caster.way) > 0.9 && self.place.distance(caster.place) < MOVES
    }

    /// Whether what stands still in the light of a lamp is drawn into its map anew in a frame,
    /// and what the map holds after that. `rank` says how many lamps matter more. Nobody
    /// draws the map of a lamp whose light nobody sees.
    fn next(before: Option<Self>, caster: &Caster, (rank, layer, frame): (usize, usize, u64)) -> (bool, Self) {
        let shown = before.and_then(|it| it.shown).filter(|_| caster.seen);
        // Not all of them in the same frame.
        let due = if before.is_some_and(|it| it.is(caster)) {
            (frame + layer as u64).is_multiple_of(RESTS)
        } else {
            (frame + rank as u64).is_multiple_of(TURNS[rank])
        };
        let rests = caster.seen && (shown.is_none() || due);
        // A map that is not drawn anew in the next frame looks from where its lamp is then: one
        // that looks from where the lamp was is inside the car by now, whose own front shades all
        // of its light in every other frame.
        let moved = before.filter(|_| TURNS[rank] > 1).map_or(Vec3::ZERO, |it| caster.place - it.place);
        let ahead = Caster { place: caster.place + moved, ..*caster };
        (rests, Self { shown: if rests { Some(ahead) } else { shown }, ..Self::of(caster) })
    }
}

/// Which map each of some lamps gets: the one that it had, even if it has moved on a little
/// since, or else one that none of them needs any more.
fn maps_of(held: &[Option<Held>; SHADES], casters: &[Caster]) -> Vec<Option<usize>> {
    let mut maps = vec![None; casters.len()];
    let mut taken = [false; SHADES];
    // Those that stand still come first: a car that passes a street lamp does not take its map.
    for still in [true, false] {
        for (caster, map) in casters.iter().zip(&mut maps).filter(|it| it.1.is_none()) {
            let own = |it: &Held| if still { it.is(caster) } else { it.follows(caster) };
            let away = |it: &usize| held[*it].map_or(f32::MAX, |held| held.place.distance_squared(caster.place));
            let found = (0..SHADES).filter(|&it| !taken[it] && held[it].as_ref().is_some_and(own)).min_by(|a, b| away(a).total_cmp(&away(b)));
            if let Some(found) = found {
                (taken[found], *map) = (true, Some(found));
            }
        }
    }
    let mut free = (0..SHADES).filter(|it| !taken[*it]);
    maps.iter_mut().filter(|it| it.is_none()).for_each(|it| *it = free.next());
    maps
}

pub struct Lamps {
    field: wgpu::Buffer,
    filled: Box<Field>,
    pipeline: wgpu::RenderPipeline,
    hazes: wgpu::Buffer,
    seen: Vec<Haze>,
    /// Those that may shed light on what the camera sees, how small that looks: the
    /// distance at which a street lamp would look as small, and which of the casters each
    /// is, counted from 1.
    close: Vec<(f32, Lamp, usize)>,
    /// How much the lamps around the camera outshine the stars, from 0 to 1.
    pub glare: f32,
    casters: Vec<Caster>,
    /// Those that throw shadows in this frame: what moves in their light is drawn into their
    /// maps anew.
    pub shades: Vec<Shade>,
    held: [Option<Held>; SHADES],
    frame: u64,
}

/// The maps of the lamps that throw shadows, and as many that only hold what stands still in
/// their light. They have to be there before any pipeline.
pub fn maps(gpu: &Gpu) -> [wgpu::Texture; 2] {
    use wgpu::TextureUsages as Usage;
    [("shadow maps of lamps", Usage::TEXTURE_BINDING | Usage::COPY_DST), ("what stands still around lamps", Usage::COPY_SRC)].map(|(label, usage)| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: MAP, height: MAP, depth_or_array_layers: SHADES as u32 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: Usage::RENDER_ATTACHMENT | usage,
            view_formats: &[],
        })
    })
}

/// Puts what stands still in the light of a lamp into its map, for what moves to be drawn on top.
pub fn rest(encoder: &mut wgpu::CommandEncoder, [still, map]: [&wgpu::TextureView; 2], layer: usize) {
    fn whole(view: &wgpu::TextureView, layer: usize) -> wgpu::TexelCopyTextureInfo<'_> {
        wgpu::TexelCopyTextureInfo {
            texture: view.texture(),
            mip_level: 0,
            origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
            aspect: wgpu::TextureAspect::All,
        }
    }
    let size = wgpu::Extent3d { width: MAP, height: MAP, depth_or_array_layers: 1 };
    encoder.copy_texture_to_texture(whole(still, layer), whole(map, layer), size);
}

/// Begins to draw into the map of a lamp, on top of what it holds or of nothing, with the view
/// of that lamp first among the groups.
pub fn pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    map: &wgpu::TextureView,
    on_top: bool,
    groups: [Option<&wgpu::BindGroup>; 4],
    times: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'a> {
    let load = if on_top { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(1.0) };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("shadows of a lamp"),
        timestamp_writes: times,
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: map,
            depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        ..Default::default()
    });
    for (index, group) in (0..).zip(groups) {
        pass.set_bind_group(index, group, &[]);
    }
    pass
}

/// What the group with the light reads. It has to be there before any pipeline.
pub fn field(gpu: &Gpu) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lamps"),
        size: size_of::<Field>() as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn hazes(gpu: &Gpu, count: usize) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("haze around lamps"),
        size: (count * size_of::<Haze>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// How much of its light a lamp sheds at a time of day, from 0 to 1. Those of the streets
/// come on one after the other, and flicker before they do. Matches `street_lamp` in
/// frame.wgsl.
fn burning(lamp: &Lamp, heavens: &Heavens) -> f32 {
    if lamp.starts <= Lamp::STEADY {
        return 1.0;
    }
    if lamp.starts < 0.0 {
        // While the sun is up the eye is closed so far that lamps look dim. Those that flash are
        // so strong that by day they would dye the whole road.
        let by_day = if lamp.starts == Lamp::FLASHES { 0.08 } else { 0.25 };
        return by_day + (1.0 - by_day) * heavens.evening;
    }
    if heavens.evening <= 0.0 || heavens.late > lamp.ends {
        return 0.0;
    }
    let on = ((heavens.lamps - 0.94 * lamp.starts) / 0.06).clamp(0.0, 1.0);
    heavens.evening * if on < 0.7 && (on * 7.0).fract() < 0.5 { 0.2 * on } else { on }
}

/// A ball around all that a lamp shines on: its middle, and how large it is.
fn lit(lamp: &Lamp) -> (Vec3, f32) {
    match lamp.cone {
        Some((way, wide)) if wide < 0.6 => (lamp.place + way * 0.55 * lamp.reach, 0.62 * lamp.reach),
        _ => (lamp.place, lamp.reach),
    }
}

impl Lamps {
    pub fn new(gpu: &Gpu, field: wgpu::Buffer, targets: &Targets<'_>) -> Self {
        let device = &gpu.device;
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/lamps.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("haze around lamps"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let instances = wgpu::VertexBufferLayout {
            array_stride: size_of::<Haze>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
        };
        // Its light is added. The alpha of what lies behind says what that is made of, and stays.
        let one = wgpu::BlendFactor::One;
        let add = |src_factor| wgpu::BlendComponent { src_factor, dst_factor: one, operation: wgpu::BlendOperation::Add };
        let blend = wgpu::BlendState { color: add(one), alpha: add(wgpu::BlendFactor::Zero) };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("haze around lamps"),
            layout: Some(targets.late),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("haze"),
                compilation_options: Default::default(),
                buffers: &[Some(instances)],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: targets.depth,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("shade_haze"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: targets.light,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            field,
            filled: Box::new(Field::zeroed()),
            pipeline,
            hazes: hazes(gpu, 256),
            seen: Vec::new(),
            close: Vec::new(),
            glare: 0.0,
            casters: Vec::new(),
            shades: Vec::new(),
            held: [None; SHADES],
            frame: 0,
        }
    }

    /// Takes in all lamps that there are for the next frame.
    pub fn follow<'a>(
        &mut self,
        gpu: &Gpu,
        [eye, forward]: [Vec3; 2],
        visible: &Volume,
        heavens: &Heavens,
        lamps: impl Iterator<Item = &'a Lamp>,
        walls: &[Wall],
    ) {
        self.close.clear();
        self.seen.clear();
        self.casters.clear();
        let furthest = AHEAD + 0.5 * SIDE as f32 * CELL;
        let mut glare = 0.0;
        for lamp in lamps {
            let burns = burning(lamp, heavens);
            let away = lamp.place.distance(eye);
            if burns <= 0.0 || away > LAST {
                continue;
            }
            let lamp = Lamp { colour: lamp.colour * burns, ..*lamp };
            if lamp.haze > 0.0 && visible.touches(lamp.place - 4.0, lamp.place + 4.0) {
                // The glass of one that hangs on a pole is to be seen from every side.
                let narrow = lamp.cone.filter(|it| *it != Lamp::DOWN);
                let (way, rim) = narrow.map_or((Vec3::ZERO, -2.0), |(way, wide)| (way, wide.cos()));
                self.seen.push(Haze { place: lamp.place.extend(lamp.haze), colour: lamp.colour.extend(rim), way: way.extend(0.0) });
            }
            let (middle, far) = lit(&lamp);
            if lamp.reach > 0.0 && away < furthest + far {
                glare += lamp.colour.element_sum() * (lamp.reach / 25.0).min(1.0) / (1.0 + (away / 12.0).powi(2));
                let small = (middle.distance(eye) - far).max(0.0) * STREET / far;
                let caster = Caster::of(&lamp).map(|it| {
                    if !self.casters.last_mut().is_some_and(|last| last.joins(&it)) {
                        self.casters.push(it);
                    }
                    self.casters.len()
                });
                if small < furthest && visible.touches(middle - far, middle + far) {
                    if let Some(caster) = caster {
                        self.casters[caster - 1].seen = true;
                    }
                    self.close.push((small, lamp, caster.unwrap_or(0)));
                }
            }
        }
        for (lamps, mut caster) in walls.iter().map(Wall::lamps) {
            for lamp in lamps {
                let (middle, far) = lit(&lamp);
                let small = (middle.distance(eye) - far).max(0.0) * STREET / far;
                if small < furthest && visible.touches(middle - far, middle + far) {
                    caster.seen = true;
                    self.close.push((small, lamp, self.casters.len() + 1));
                }
                glare += lamp.colour.element_sum() / (1.0 + (lamp.place.distance(eye) / 12.0).powi(2));
            }
            self.casters.push(caster);
        }
        self.glare = 1.0 - (-0.012 * glare).exp();
        let layers = self.shade([eye, forward]);
        self.fill([eye, forward], furthest, &layers);
        // Every pixel looks at their number first, so without any the rest does not matter.
        let used = if self.filled.count > 0 { size_of::<Field>() } else { 16 };
        gpu.queue.write_buffer(&self.field, 0, &bytemuck::bytes_of(&*self.filled)[..used]);
        if self.hazes.size() < size_of_val(&self.seen[..]) as u64 {
            self.hazes = hazes(gpu, self.seen.len().next_power_of_two());
        }
        if !self.seen.is_empty() {
            gpu.queue.write_buffer(&self.hazes, 0, bytemuck::cast_slice(&self.seen));
        }
    }

    /// Gives the maps to the lamps whose shadows matter most, and finds out around which of
    /// them what stands still has to be drawn anew in this frame: around those that have moved,
    /// and now and then around the others. Returns the map of each caster, counted from 1, or 0
    /// for none.
    fn shade(&mut self, view: [Vec3; 2]) -> Vec<u32> {
        self.frame += 1;
        self.shades.clear();
        let chosen = chosen(&self.casters, view);
        let casters: Vec<Caster> = chosen.iter().map(|it| self.casters[it.0]).collect();
        let maps = maps_of(&self.held, &casters);
        let mut layers = vec![0; self.casters.len()];
        for (rank, (((index, dark), caster), layer)) in chosen.into_iter().zip(&casters).zip(maps).enumerate() {
            let Some(layer) = layer else { continue };
            let before = self.held[layer].filter(|it| it.follows(caster));
            let (rests, held) = Held::next(before, caster, (rank, layer, self.frame));
            self.held[layer] = Some(held);
            // Its map looks from where the lamp was when it was last drawn whole.
            let Some(shown) = held.shown else { continue };
            let (place, near, far) = shown.range();
            let matrix = shown.sees();
            let texel = 2.0 * shown.wide.tan() / MAP as f32;
            self.filled.shades[layer] = Shaded { matrix, place, texel, dark, far, near, broad: shown.broad };
            layers[index] = layer as u32 + 1;
            // Most of what stands in its light is some ten metres away.
            let cascade = Cascade::of_lamp(matrix, 10.0 * texel);
            self.shades.push(Shade { cascade, volume: Volume::new(matrix), layer, place, way: shown.way, far, rests });
        }
        layers
    }

    /// Sorts them into the grid. If there are too many, those that look smallest fade out.
    fn fill(&mut self, [eye, forward]: [Vec3; 2], furthest: f32, layers: &[u32]) {
        let mut limit = furthest;
        if self.close.len() > MOST {
            self.close.select_nth_unstable_by(MOST, |a, b| a.0.total_cmp(&b.0));
            limit = self.close[MOST].0.min(limit);
            self.close.truncate(MOST);
        }
        // A square that is full leaves out those that come last.
        self.close.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let ahead = vec2(forward.x, forward.z).normalize_or_zero() * AHEAD;
        let field = &mut *self.filled;
        field.corner = (((vec2(eye.x, eye.z) + ahead) / CELL).floor() - 0.5 * SIDE as f32) * CELL;
        field.cell = CELL;
        field.count = self.close.len() as u32;
        if self.close.is_empty() {
            return;
        }
        field.squares.fill([0; ROOM]);
        for (number, (small, lamp, caster)) in (1..=u8::MAX).zip(&self.close) {
            let left = 1.0 - share(0.8 * limit, limit, *small);
            let (way, rim, core) = lamp.cone.map_or((Vec3::ZERO, -2.0, -2.0), |(way, wide)| (way, wide.cos(), (0.5 * wide).cos()));
            let shade = caster.checked_sub(1).map_or(0, |it| layers[it]);
            field.lamps[usize::from(number) - 1] =
                Shining { place: lamp.place, reach: lamp.reach, colour: lamp.colour * left, rim, way, core, shade, _pad: [0; 3] };
            enter(&mut field.squares, field.corner, lamp, number);
        }
    }

    /// Draws the haze around them over everything else, in the pass of the water.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.seen.is_empty() {
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.hazes.slice(..));
            pass.draw(0..4, 0..self.seen.len() as u32);
        }
    }
}

/// Whether a narrow cone that shines along the ground passes over a square, some way ahead of
/// the lamp and with some room to spare.
fn passes(lamp: &Lamp, middle: Vec2) -> bool {
    /// Half the way across a square, from corner to corner.
    const ROUND: f32 = 0.71 * CELL;
    let Some((way, wide)) = lamp.cone.filter(|it| it.1 < 0.6 && it.0.y.abs() < 0.3) else { return true };
    let ahead = vec2(way.x, way.z).normalize_or_zero();
    let off = middle - vec2(lamp.place.x, lamp.place.z);
    let (along, aside) = (off.dot(ahead), off.perp_dot(ahead).abs());
    along > -ROUND && aside < (along + ROUND) * (1.1 * wide).tan() + ROUND
}

/// Tells every square that a lamp shines on about it, by its number.
fn enter(squares: &mut [Square], corner: Vec2, lamp: &Lamp, number: u8) {
    let (middle, far) = lit(lamp);
    let own = (vec2(middle.x, middle.z) - corner) / CELL;
    let far = far / CELL;
    let last = SIDE as f32 - 1.0;
    if own.min_element() < -far || own.max_element() > last + 1.0 + far {
        return;
    }
    let cell = |it: f32| it.floor().clamp(0.0, last) as usize;
    for z in cell(own.y - far)..=cell(own.y + far) {
        for x in cell(own.x - far)..=cell(own.x + far) {
            let low = vec2(x as f32, z as f32);
            if own.distance(own.clamp(low, low + 1.0)) < far
                && passes(lamp, corner + (low + 0.5) * CELL)
                && let Some(free) = squares[z * SIDE + x].iter_mut().find(|it| **it == 0)
            {
                *free = number;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::Sun;

    fn heavens(elevation: f32) -> Heavens {
        Heavens::of(Sun { azimuth: 262.0, elevation })
    }

    #[test]
    fn street_lamps_come_on_one_after_the_other() {
        let burning_at = |height: f32| {
            let all = (0..=100).map(|it| Lamp { starts: it as f32 / 100.0, ..Lamp::new(Vec3::ZERO, Lamp::WARM, 20.0) });
            all.filter(|it| burning(it, &heavens(height)) > 0.0).count()
        };
        assert_eq!(burning_at(2.0), 0);
        let counts: Vec<_> = (0..60).map(|step| burning_at(2.0 - 0.1 * step as f32)).collect();
        assert!(counts.is_sorted(), "{counts:?}");
        assert!(counts.windows(2).all(|it| it[1] - it[0] < 6), "{counts:?}");
        assert_eq!(burning_at(-4.0), 101);
        let shop = Lamp { ends: 0.2, ..Lamp::new(Vec3::ZERO, Lamp::WARM, 8.0) };
        assert!(burning(&shop, &heavens(-8.0)) > 0.0 && burning(&shop, &heavens(-60.0)) == 0.0);
        let hall = Lamp { starts: Lamp::ALWAYS, ..shop };
        assert!(burning(&hall, &heavens(50.0)) > 0.0 && burning(&hall, &heavens(-8.0)) == 1.0);
        let market = Lamp { starts: Lamp::STEADY, ..shop };
        assert!([50.0, -8.0, -60.0].iter().all(|it| burning(&market, &heavens(*it)) == 1.0));
    }

    #[test]
    fn a_square_knows_every_lamp_that_reaches_it() {
        let mut squares = vec![[0; ROOM]; SIDE * SIDE];
        let corner = vec2(-256.0, -256.0);
        let lamp = |x, z, reach| Lamp::new(Vec3::new(x, 5.0, z), Lamp::WARM, reach);
        let ahead = Vec3::new(0.6, -0.06, 0.8).normalize();
        let lamps = [
            lamp(3.0, -7.0, 21.0),
            lamp(-255.0, 250.0, 12.0),
            lamp(300.0, 0.0, 30.0),
            Lamp { cone: Some((ahead, 0.52)), ..lamp(20.0, 30.0, 85.0) },
        ];
        for (number, it) in (1..).zip(&lamps) {
            enter(&mut squares, corner, it, number);
        }
        // Looks at places three to a square instead of only at the middle of each.
        for step in 0..9 * SIDE * SIDE {
            let at = corner + (vec2((step % (3 * SIDE)) as f32, (step / (3 * SIDE)) as f32) + 0.5) * CELL / 3.0;
            let square = ((at - corner) / CELL).floor();
            let all = squares[square.y as usize * SIDE + square.x as usize];
            for (number, it) in (1..).zip(&lamps) {
                let off = Vec3::new(at.x, it.place.y, at.y) - it.place;
                let inside = it.cone.is_none_or(|(way, wide)| off.normalize_or_zero().dot(way) > wide.cos());
                assert!(all.contains(&number) || !inside || off.length() >= it.reach, "lamp {number} reaches {at}");
                let far = off.length() > 1.2 * it.reach + 1.5 * CELL;
                assert!(!all.contains(&number) || !far, "lamp {number} does not reach {at}");
            }
        }
        let known = squares.iter().filter(|it| it.contains(&4)).count();
        assert!(known < 120, "the cone of a car lamp is in {known} squares");
    }

    fn headlight(place: Vec3) -> Lamp {
        let ahead = vec3(1.0, -0.06, 0.0).normalize();
        Lamp { cone: Some((ahead, 0.52)), ..Lamp::new(place, vec3(1.0, 0.92, 0.78) * 7.0, 90.0) }
    }

    fn street_lamp(place: Vec3) -> Lamp {
        Lamp { cone: Some(Lamp::DOWN), ..Lamp::new(place, vec3(1.0, 0.70, 0.38) * 15.0, STREET) }
    }

    fn casters(lamps: &[Lamp]) -> Vec<Caster> {
        let mut all: Vec<Caster> = Vec::new();
        for it in lamps.iter().filter_map(Caster::of) {
            if !all.last_mut().is_some_and(|last| last.joins(&it)) {
                all.push(it);
            }
        }
        all
    }

    #[test]
    fn the_two_lamps_of_a_car_throw_shadows_as_one() {
        let lamps = [
            headlight(vec3(0.0, 0.7, -0.6)),
            headlight(vec3(0.0, 0.7, 0.6)),
            street_lamp(vec3(4.0, 8.3, 5.0)),
            street_lamp(vec3(30.0, 8.3, 5.0)),
            // The red ones at its back, and a bulb in a room, are too small for that.
            Lamp { cone: Some((Vec3::NEG_X, 1.35)), ..Lamp::new(vec3(-4.0, 0.8, 0.0), vec3(1.0, 0.045, 0.02) * 5.0, 6.5) },
            Lamp::new(vec3(9.0, 2.2, 9.0), Lamp::WARM * 3.0, 7.5),
        ];
        let all = casters(&lamps);
        assert_eq!(all.len(), 3);
        assert!(all[0].pair && all[0].place == vec3(0.0, 0.7, 0.0) && !all[1].pair && !all[2].pair);
        assert!((all[0].power - 2.0 * Caster::of(&lamps[0]).unwrap().power).abs() < 1e-4);
    }

    #[test]
    fn the_map_of_a_lamp_holds_what_it_shines_on() {
        let car = [headlight(vec3(0.0, 0.7, -0.6)), headlight(vec3(0.0, 0.7, 0.6))];
        let street = [street_lamp(vec3(4.0, 8.3, 5.0))];
        for lamps in [&car[..], &street[..]] {
            let caster = casters(lamps)[0];
            let matrix = caster.sees();
            let (eye, _, far) = caster.range();
            // The two lamps of a car shine on the same from some metres away, where most of their
            // light goes.
            let (most, nearest) = if caster.pair { (0.75, 3.0) } else { (0.98, 1.0) };
            for (lamp, step) in lamps.iter().flat_map(|it| (0..400).map(move |step| (it, step))) {
                let (way, wide) = lamp.cone.unwrap();
                // All over its cone, as far to the side as its map looks, from a metre away.
                let off = (most * wide).min(0.9 * caster.wide) * ((step % 20) as f32 / 19.0).sqrt();
                let aside = glam::Quat::from_axis_angle(way, 2.4 * step as f32) * way.any_orthonormal_vector();
                let away = nearest + (0.8 * far - nearest) * (step / 20) as f32 / 19.0;
                let at = lamp.place + (way * off.cos() + aside * off.sin()) * away;
                let spot = matrix.project_point3(at);
                assert!(spot.x.abs().max(spot.y.abs()) < 0.86 && (0.0..1.0).contains(&spot.z), "{at} is at {spot}");
                // What stands between it and the lamp is closer in its map, at the same place.
                let closer = matrix.project_point3(eye.lerp(at, 0.7));
                assert!(closer.z < spot.z && closer.truncate().distance(spot.truncate()) < 1e-3, "{closer} before {spot}");
                assert!(Volume::new(matrix).touches(at - 0.1, at + 0.1));
            }
            // Nothing behind it is in its map.
            assert!(!Volume::new(matrix).touches(eye - caster.way * 3.0 - 0.5, eye - caster.way * 3.0 + 0.5));
        }
    }

    #[test]
    fn the_lamps_that_matter_most_throw_shadows() {
        // A street with lamps on both sides, and a car that somebody has just got out of.
        let side = |it: i32| if it % 2 == 0 { 6.0 } else { -6.0 };
        let mut lamps: Vec<Lamp> = (-24..=24).map(|it| street_lamp(vec3(12.5 * it as f32 + 3.0, 8.3, side(it)))).collect();
        lamps.extend([headlight(vec3(5.5, 0.7, -0.6)), headlight(vec3(5.5, 0.7, 0.6))]);
        let all = casters(&lamps);
        let eye = vec3(0.0, 2.2, 0.0);
        let first = chosen(&all, [eye, Vec3::X]);
        assert_eq!(first.len(), SHADES);
        assert!(all[first[0].0].pair && first[0].1 == 1.0, "the lamps of the car come first");
        // As the camera goes along the street, no shadow is there or gone all at once.
        let mut before = vec![0.0; all.len()];
        for step in 0..1500 {
            let mut now = vec![0.0; all.len()];
            for (index, dark) in chosen(&all, [eye + Vec3::X * 0.1 * step as f32, Vec3::X]) {
                assert!((0.0..=1.0).contains(&dark));
                now[index] = dark;
            }
            let jumps = now.iter().zip(&before).any(|(now, before): (&f32, &f32)| (now - before).abs() > 0.2);
            assert!(step == 0 || !jumps, "{step}: {before:?} and then {now:?}");
            before = now;
        }
        assert!(chosen(&all, [vec3(0.0, 2.2, 500.0), Vec3::X]).is_empty(), "far away from all of them nothing does");
        // Nor as somebody turns around where they stand, and those that they look at come first.
        let mut before: Option<Vec<f32>> = None;
        for step in 0..=360 {
            let turned = (step as f32).to_radians();
            let forward = vec3(turned.cos(), 0.0, turned.sin());
            let mut now = vec![0.0; all.len()];
            for (index, dark) in chosen(&all, [eye, forward]) {
                now[index] = dark;
            }
            if let Some(before) = &before {
                let jumps = now.iter().zip(before).any(|(now, before)| (now - before).abs() > 0.2);
                assert!(!jumps, "{step}: {before:?} and then {now:?}");
            }
            before = Some(now);
        }
        let [ahead, behind] = [Vec3::X, Vec3::NEG_X].map(|forward| all[26].matters([vec3(0.0, 2.2, 0.0), forward]));
        assert!(all[26].place.x > 20.0 && ahead > 1.5 * behind, "{ahead} ahead and {behind} behind");
    }

    #[test]
    fn a_lamp_keeps_its_map_while_others_come_and_go() {
        let street: Vec<Caster> = (0..SHADES).map(|it| Caster::of(&street_lamp(vec3(25.0 * it as f32, 8.3, 6.0))).unwrap()).collect();
        let mut held = [None; SHADES];
        let first = maps_of(&held, &street);
        assert!(first.iter().all(Option::is_some) && first.iter().collect::<std::collections::HashSet<_>>().len() == SHADES);
        for (caster, map) in street.iter().zip(&first) {
            held[map.unwrap()] = Some(Held::of(caster));
        }
        // A car comes along, right below the second lamp, and the last lamp is too far away now.
        let car = |x: f32| Caster::of(&headlight(vec3(x, 0.7, 4.0))).unwrap();
        let mut now = vec![car(25.0)];
        now.extend(&street[..SHADES - 1]);
        let second = maps_of(&held, &now);
        assert_eq!(second[1..], first[..SHADES - 1], "those that stand still keep theirs");
        assert!(second[0].is_some() && !second[1..].contains(&second[0]), "the car gets one that nobody needs");
        held[second[0].unwrap()] = Some(Held::of(&now[0]));
        // A frame later it has driven on, and still has the same map.
        now[0] = car(26.2);
        assert_eq!(maps_of(&held, &now), second);
    }

    #[test]
    fn what_stands_still_is_drawn_anew_now_and_then() {
        let lamp = Caster { seen: true, ..Caster::of(&street_lamp(vec3(0.0, 8.3, 0.0))).unwrap() };
        let (rank, layer) = (SHADES - 1, 2);
        let mut held = None;
        let mut drawn = Vec::new();
        for frame in 1..=60 {
            let (rests, next) = Held::next(held, &lamp, (rank, layer, frame));
            assert_eq!(next.shown, Some(lamp), "its map looks from where it hangs");
            held = Some(next);
            drawn.extend(rests.then_some(frame));
        }
        assert_eq!(drawn[0], 1, "at once when it gets its map");
        assert!(drawn[1..].windows(2).all(|it| it[1] - it[0] == RESTS), "and then every few frames: {drawn:?}");
        // Around a lamp that moves in every frame, if it matters most.
        let car = |frame: u64| Caster { seen: true, ..Caster::of(&headlight(vec3(0.5 * frame as f32, 0.7, 0.0))).unwrap() };
        let mut held = None;
        for frame in 1..=30 {
            let (rests, next) = Held::next(held, &car(frame), (0, 1, frame));
            assert!(rests && next.follows(&car(frame)) && next.shown == Some(car(frame)));
            held = Some(next);
        }
        // If it matters less, in every other frame. Its map looks from where the lamp is in the
        // frame between those, and never from behind it.
        let mut held = None;
        for frame in 1..=30 {
            let (rests, next) = Held::next(held, &car(frame), (1, 1, frame));
            // Only as it gets its map nobody knows yet how fast it goes.
            let from = match frame {
                1 | 2 => 1,
                _ if rests => frame + 1,
                _ => frame,
            };
            assert_eq!(next.shown, Some(car(from)), "frame {frame}");
            held = Some(next);
        }
        // Nobody draws the map of a lamp whose light nobody sees, until somebody does.
        let hidden = Caster { seen: false, ..lamp };
        let (rests, held) = Held::next(None, &hidden, (rank, layer, 7));
        assert!(!rests && held.shown.is_none());
        assert!(Held::next(Some(held), &lamp, (rank, layer, 8)).0);
    }
}
