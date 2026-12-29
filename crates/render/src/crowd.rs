//! The people in the streets. All parts that they are put together from lie on the GPU
//! once, all in the same two buffers, in versions of different fineness. Everybody is a
//! few of those, as tall, as heavy and in such colours as their own numbers say. Whoever
//! wears the same thing and is about as far away is drawn together, piece by piece. See
//! crowd.wgsl.

mod fingers;
mod phone;

use std::ops::Range;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3, vec4};
use studio_assets::Format;
use studio_assets::crowd::{self, Corner, Dye, FINE_SIDE, FINENESS, Feet, LEVELS, Look, Moves, Passers, Piece, SIDE, Walker, Wardrobe};
use studio_core::{Gpu, Wind};
use wgpu::util::DeviceExt;

use crate::actors::Mover;
use crate::frame::{CASCADES, Cascade, Volume};
use crate::lamps::{SHADES, Shade};
use crate::people::{COARSEST_SHADOW, coarser_for};
use crate::plants::Targets;
use fingers::Fingers;

/// A box around somebody in their own frame, whatever they do. It begins a little
/// above the ground, which does not move along with them.
const AROUND: (Vec3, Vec3) = (vec3(-0.75, 0.03, -0.80), vec3(0.75, 2.15, 0.80));
/// The same around somebody who lies there, however they are turned.
const LYING: (Vec3, Vec3) = (vec3(-1.25, 0.02, -1.25), vec3(1.25, 2.1, 1.25));

/// Which people the wardrobe puts together. Their colours are up to the game.
const SEED: u64 = 11;

/// Matches `Walker` in crowd.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct WalkerData {
    place: Mat4,
    /// Where their bones begin, and which picture their skin has. Then for the people of the
    /// story which fine pictures they have, and where the rows begin that move their face.
    first: [u32; 4],
    shape: Vec4,
    body: Vec4,
    tuck: Vec4,
    top: Vec4,
    top_was: Vec4,
    below: Vec4,
    below_was: Vec4,
    shoes: Vec4,
    tint: Vec4,
    face: Vec4,
    left: Vec4,
    right: Vec4,
    /// Where the lips are, and 1 for a fine head.
    mouth: Vec4,
    /// How the picture lies on the skin above the eyes, or where the eyeballs and the tip of
    /// the nose are, and whether the nape is seen down to the body.
    lids: [Vec4; 3],
    /// Which way the air goes that comes at them, and how many metres a second.
    air: Vec4,
}

/// Somebody as the wardrobe put them together.
struct Held {
    look: Look,
    /// Which pieces they are made of.
    pieces: Vec<usize>,
    /// What only the people of the story have.
    fingers: Option<Fingers>,
    /// All about them that is the same in every frame.
    data: WalkerData,
}

impl Held {
    /// `pieces` are all pieces that anybody is made of so far.
    fn new(look: Look, wardrobe: &Wardrobe, pieces: &mut Vec<Piece>) -> Self {
        let head = &wardrobe.heads[look.person];
        let attire = &wardrobe.attires[look.attire];
        let shoes = &wardrobe.shoes[look.shoes];
        let garments = [attire.top, attire.below].map(|it| it.map(|it| &wardrobe.garments[it]));
        let worn = garments.iter().zip(&attire.shown).filter_map(|(garment, shown)| shown.as_ref().or(garment.map(|it| &it.piece)));
        let hands = head.hands.as_ref().zip(attire.armless.as_ref());
        let fingers = hands.and_then(|(it, _)| Fingers::new(it, &look));
        let hands = hands.filter(|_| fingers.is_some());
        let skin = hands.map_or(&attire.skin, |it| it.1);
        let fine = hands.into_iter().flat_map(|it| [Some(&it.0.piece), attire.chest.as_ref()]).flatten();
        let all = [skin, &shoes.skin, &head.piece, &shoes.piece].into_iter().chain(fine).chain(worn);
        let mut number = |piece: &Piece| {
            pieces.iter().position(|it| it == piece).unwrap_or_else(|| {
                pieces.push(piece.clone());
                pieces.len() - 1
            })
        };
        let own = all.filter(|it| it.levels.first().is_some_and(|it| it[1] > it[0])).map(&mut number).collect();
        let neck = wardrobe.bodies.iter().find(|it| it.sex == look.sex).and_then(|it| it.bones.iter().find(|it| it.name == "Neck"));
        let neck = neck.map_or(vec3(0.0, 1.48, -0.03), |it| it.at);
        // Where nothing is printed, all that differs from the fabric is wear.
        let fabric = |index: usize| garments[index].map_or(Vec4::ZERO, |it| it.fabric.extend(if it.dyed > 0.9 { 0.55 } else { 0.22 }));
        let skirt = garments.iter().flatten().find_map(|it| it.skirt).map_or([0.0; 2], |it| [it.top, it.low]);
        let (line, side) = attire.tuck.map_or((0.0, 0.0), |it| (it.line, if it.top { 1.0 } else { -1.0 }));
        let data = WalkerData {
            first: [0, head.layer, head.fine.map_or(0, |it| it.layer), head.fine.map_or(0, |it| it.first)],
            shape: Vec4::new(look.size, look.build, look.lift, attire.thick),
            // Fixed across frames and LOD changes. Keep the authored cast intact.
            body: if look.cast.is_none() {
                let trait_of = |n:usize| ((look.person*37 + look.attire*n)%101) as f32 / 100.0;
                Vec4::new(trait_of(17)*2.0-1.0, trait_of(31), trait_of(47), trait_of(59))
            } else {Vec4::ZERO},
            tuck: Vec4::new(line, side, neck.y, neck.z),
            top_was: fabric(0),
            below_was: fabric(1),
            left: head.eyes[0].extend(skirt[0]),
            right: head.eyes[1].extend(skirt[1]),
            mouth: head.mouth.extend(if head.fine.is_some() { 1.0 } else { 0.0 }),
            tint: Vec4::W * head.fine.map_or(0.0, |it| it.iris),
            lids: if let Some(fine) = head.fine {
                [fine.balls[0], fine.balls[1], fine.nose.extend(fine.nape)]
            } else {
                let [a, b] = head.lids;
                [vec4(a.u.x, a.u.y, a.v.x, a.v.y), vec4(b.u.x, b.u.y, b.v.x, b.v.y), vec4(a.u.z, a.v.z, b.u.z, b.v.z)]
            },
            ..WalkerData::default()
        };
        Self { look, pieces: own, fingers, data }
    }

    /// Everything about them in a frame.
    fn now(&self, it: &Walker) -> WalkerData {
        let linear = |colour: [u8; 3]| Vec3::from(colour.map(studio_assets::linear));
        let dyed = |dye: Dye, was: Vec4| dye.fabric.map_or(was.truncate(), linear).extend(dye.turn);
        let clothes = &it.clothes;
        // The soles and the laces of trainers are white, but the boots of the police are all black.
        let of_shoes = match (self.look.feet, self.look.cast.as_deref()) {
            (Feet::Trainers, Some("officer" | "officer2" | "officer3")) => 1.0,
            (Feet::Trainers, _) => 0.12,
            _ => 0.75,
        };
        WalkerData {
            place: it.now,
            first: [it.first as u32, self.data.first[1], self.data.first[2], self.data.first[3]],
            top: dyed(clothes.top, self.data.top_was),
            below: dyed(clothes.below, self.data.below_was),
            shoes: linear(clothes.shoes).extend(of_shoes),
            tint: Vec4::new(clothes.skin, clothes.hair, clothes.grey, self.data.tint.w),
            face: Vec4::new(it.face.shut, it.face.open, it.face.brows, it.face.smile),
            ..self.data
        }
    }
}

/// The air that comes at somebody: the wind less their own way, or only that in a room. Whoever sits in a car
/// takes it along.
fn air_of(it: &Walker, wind: &Wind, passed: f32) -> Vec4 {
    /// Nobody is faster than this. They were put somewhere else.
    const FASTEST: f32 = 60.0;
    if it.rides {
        return Vec4::ZERO;
    }
    let (now, before) = (it.now.w_axis.truncate(), it.before.w_axis.truncate());
    let goes = if passed > 0.0 { (now - before) / passed } else { Vec3::ZERO };
    let goes = if goes.length() < FASTEST { goes } else { Vec3::ZERO };
    let blows = if it.sheltered { Vec2::ZERO } else { wind.velocity(vec2(now.x, now.z)) };
    let air = vec3(blows.x, 0.0, blows.y) - goes;
    air.normalize_or_zero().extend(air.length())
}

/// Some who wear the same thing, drawn together: the range among the instances.
struct Batch {
    piece: usize,
    level: usize,
    instances: Range<u32>,
}

pub struct Crowd {
    layout: wgpu::BindGroupLayout,
    scene: wgpu::RenderPipeline,
    /// The same as a mirror shows them.
    mirror: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    held: Vec<Held>,
    pieces: Vec<Piece>,
    /// The pieces that are phones, for men and women, in the left hand and in the right one.
    phones: [[usize; 2]; 2],
    corners: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
    /// The pictures of everybody, and for the people of the story the colours and the finest
    /// shape of their heads.
    pictures: [wgpu::TextureView; 3],
    /// How the corners of those heads move.
    moves: wgpu::Buffer,
    walkers: wgpu::Buffer,
    bones: wgpu::Buffer,
    /// Whom each instance shows, for all passes one after the other.
    order: wgpu::Buffer,
    group: wgpu::BindGroup,
    passers: Passers,
    movers: Vec<Mover>,
    /// For the scene, then for each cascade, for a mirror, and last for each lamp that throws
    /// shadows.
    batches: [Vec<Batch>; 2 + CASCADES + SHADES],
    moved: bool,
}

impl Crowd {
    /// The layouts are those of the frame, the maps of the terrain, the light, and
    /// what stands in its place in shadow passes.
    pub fn new(gpu: &Gpu, [frame, terrain, light, nothing]: [&wgpu::BindGroupLayout; 4], targets: &Targets<'_>) -> Self {
        let device = &gpu.device;
        let layout = layout(device);
        let groups = |label, third| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(frame), Some(terrain), Some(third), Some(&layout)],
                immediate_size: 0,
            })
        };
        let (scene, shadows) = (groups("crowd", light), groups("shadows of the crowd", nothing));
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/marks.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/noise.wgsl",
            "shaders/drape.wgsl",
            "shaders/crowd.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("crowd"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let corners = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Snorm16x4, 2 => Unorm16x2, 3 => Uint8x4, 4 => Unorm8x4, 5 => Unorm8x4, 6 => Snorm16x4
            ],
        })];
        let pipeline = |label, layout, vertex, fragment: Option<&str>, front_face, compare, bias, samples| {
            let colours = [Some(targets.light.into())];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &corners,
                },
                // One sees into sleeves, and into hair that hangs loose.
                primitive: wgpu::PrimitiveState { front_face, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: targets.depth,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias,
                }),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: fragment.map(|entry| wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &colours,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // The camera's depth is reversed, a shadow map's is not.
        use wgpu::CompareFunction::{Greater, Less};
        let shadow_bias = wgpu::DepthBiasState { constant: 1, slope_scale: 1.5, clamp: 0.0 };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("crowd"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        use wgpu::TextureFormat::{Rgba8Unorm, Rgba8UnormSrgb};
        let pictures = [Rgba8UnormSrgb, Rgba8UnormSrgb, Rgba8Unorm].map(|format| pictures(gpu, format, [1, 1], 1).create_view(&ARRAY));
        let [walkers, bones, order, moves] = [
            list::<WalkerData>(device, "crowd", 16),
            list::<[Vec4; 2]>(device, "bones of the crowd", 512),
            list::<u32>(device, "order of the crowd", 64),
            list::<Moves>(device, "faces of the crowd", 1),
        ];
        // A mirror swaps left and right, and with that what goes around which way.
        use wgpu::FrontFace::{Ccw, Cw};
        let one = |label, entry, front| pipeline(label, &scene, "stroll", Some(entry), front, Greater, Default::default(), targets.samples);
        Self {
            scene: one("crowd", "shade_walker", Ccw),
            mirror: one("crowd in a mirror", "shade_walker_mirrored", Cw),
            shadow: pipeline("shadows of the crowd", &shadows, "stroll_shadow", None, Ccw, Less, shadow_bias, 1),
            group: group(device, &layout, [&walkers, &bones, &order, &moves], &pictures, &sampler),
            layout,
            sampler,
            held: Vec::new(),
            pieces: Vec::new(),
            phones: [[usize::MAX; 2]; 2],
            corners: None,
            indices: None,
            pictures,
            moves,
            walkers,
            bones,
            order,
            passers: Passers::default(),
            movers: Vec::new(),
            batches: Default::default(),
            moved: false,
        }
    }

    /// Takes in everybody from the library.
    pub fn load(&mut self, gpu: &Gpu, library: &Path) -> Result<(), String> {
        let mut crowd = crowd::open(&library.join(crowd::FILE))?;
        if !gpu.device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
            return Err("this GPU can't read compressed textures".into());
        }
        self.clear();
        self.held.clear();
        self.pieces.clear();
        for look in crowd.wardrobe.looks(SEED) {
            self.held.push(Held::new(look, &crowd.wardrobe, &mut self.pieces));
        }
        for body in &crowd.wardrobe.bodies {
            if let Some(phones) = phone::held(body, &mut crowd.corners, &mut crowd.indices) {
                let first = self.pieces.len();
                self.phones[body.sex as usize] = [first, first + 1];
                self.pieces.extend(phones);
            }
        }
        let buffer = |bytes: &[u8], usage| {
            let label = Some("crowd");
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label, contents: bytes, usage })
        };
        self.corners = Some(buffer(bytemuck::cast_slice(&crowd.corners), wgpu::BufferUsages::VERTEX));
        self.indices = Some(buffer(bytemuck::cast_slice(&crowd.indices), wgpu::BufferUsages::INDEX));
        use wgpu::TextureFormat::{Bc5RgUnorm, Bc7RgbaUnormSrgb};
        let texture = pictures(gpu, Bc7RgbaUnormSrgb, [SIDE, SIDE], crowd.pictures.len().max(1) as u32);
        for (layer, picture) in crowd.pictures.iter().enumerate() {
            crate::surfaces::upload(gpu, &texture, layer as u32, Format::Colour, picture)?;
        }
        self.pictures[0] = texture.create_view(&ARRAY);
        if !crowd.fine.is_empty() {
            for (kind, (format, blocks)) in [(Bc7RgbaUnormSrgb, Format::Colour), (Bc5RgUnorm, Format::Pair)].into_iter().enumerate() {
                let texture = pictures(gpu, format, [FINE_SIDE, FINE_SIDE / 2], crowd.fine.len() as u32);
                for (layer, both) in crowd.fine.iter().enumerate() {
                    crate::surfaces::upload(gpu, &texture, layer as u32, blocks, &both[kind])?;
                }
                self.pictures[1 + kind] = texture.create_view(&ARRAY);
            }
            self.moves = buffer(bytemuck::cast_slice(&crowd.moves), wgpu::BufferUsages::STORAGE);
        }
        self.regroup(gpu);
        Ok(())
    }

    /// What everybody is like whom the wardrobe put together, by the numbers that walkers
    /// know them by.
    pub fn looks(&self) -> Vec<Look> {
        self.held.iter().map(|it| it.look.clone()).collect()
    }

    /// Replaces who is drawn.
    pub fn set(&mut self, passers: Passers) {
        let mut passers = passers;
        passers.walkers.retain(|it| {
            self.held.get(it.look).is_some_and(|held| it.first + held.look.bones.len() <= passers.bones.len())
        });
        self.moved = passers.walkers.len() != self.passers.walkers.len()
            || passers.bones != self.passers.bones
            || passers.walkers.iter().any(|it| it.now != it.before);
        let mover = |it: &Walker| {
            let (low, high) = if it.lies { LYING } else { AROUND };
            Mover { now: it.now, before: it.before, low, high }
        };
        // Whoever sits in a car moves along with it.
        self.movers = passers.walkers.iter().filter(|it| !it.rides).map(mover).collect();
        self.passers = passers;
    }

    pub fn clear(&mut self) {
        self.passers = Passers::default();
        self.movers.clear();
        self.moved = false;
        self.batches.iter_mut().for_each(Vec::clear);
    }

    /// Brings them to the GPU for a frame, seen from `eye`, and puts together who is
    /// drawn at once. A metre that is one metre away fills `pixels` of the picture.
    /// `mirrored` is what a mirror can show. The wind takes hold of their clothes, and `passed` is how many
    /// seconds after the last frame this is.
    #[allow(clippy::too_many_arguments)]
    pub fn follow(
        &mut self,
        gpu: &Gpu,
        eye: Vec3,
        pixels: f32,
        [visible, mirrored]: [Option<&Volume>; 2],
        cascades: &[Cascade; CASCADES],
        shades: &[Shade],
        (wind, passed): (&Wind, f32),
    ) {
        self.batches.iter_mut().for_each(Vec::clear);
        if self.passers.walkers.is_empty() {
            return;
        }
        let mut data = Vec::with_capacity(self.passers.walkers.len());
        // A box around everybody in the world, and how fine they need to be.
        let mut stand = Vec::with_capacity(self.passers.walkers.len());
        for it in &self.passers.walkers {
            data.push(WalkerData { air: air_of(it, wind, passed), ..self.held[it.look].now(it) });
            let (low, high) = if it.lies { LYING } else { AROUND };
            let own = it.now.inverse().transform_point3(eye);
            let away = own.distance(own.clamp(low * 0.35, high * vec3(0.35, 0.85, 0.35))).max(0.1);
            let level = FINENESS.iter().filter(|&&it| pixels / away < it).count();
            let (low, high) = crate::cars::around(&it.now, low, high);
            stand.push((low, high, level));
        }
        let mut order: Vec<u32> = Vec::new();
        for (index, batches) in self.batches.iter_mut().enumerate() {
            let volume;
            let (seen, coarser) = if let Some(lamp) = index.checked_sub(2 + CASCADES) {
                // Its map is too coarse to tell a simpler version from the one that is drawn.
                let Some(shade) = shades.get(lamp) else { continue };
                (shade.volume(), 1)
            } else if let Some(cascade) = index.checked_sub(1).and_then(|it| cascades.get(it)) {
                if cascade.texel > COARSEST_SHADOW {
                    continue;
                }
                volume = Volume::new(cascade.matrix);
                (&volume, coarser_for(cascade.texel))
            } else if let Some(seen) = if index == 0 { visible } else { mirrored } {
                (seen, 0)
            } else {
                continue;
            };
            let mut chosen: Vec<(usize, usize, u32)> = Vec::with_capacity(stand.len() * 6);
            for (number, ((low, high, level), it)) in stand.iter().zip(&self.passers.walkers).enumerate() {
                if (index == 0 || !it.rides) && seen.touches(*low, *high) {
                    let level = (level + coarser).min(LEVELS - 1);
                    let held = &self.held[it.look];
                    let phone = it.phone.filter(|_| level < LEVELS - 1).map(|side| self.phones[held.look.sex as usize][side.min(1)]);
                    let pieces = held.pieces.iter().copied().chain(phone.filter(|&it| it < self.pieces.len()));
                    chosen.extend(pieces.map(|piece| (piece, level, number as u32)));
                }
            }
            chosen.sort_unstable();
            for (piece, level, number) in chosen {
                let place = order.len() as u32;
                order.push(number << 3 | index.saturating_sub(1).min(CASCADES - 1) as u32);
                match batches.last_mut() {
                    Some(last) if last.piece == piece && last.level == level => last.instances.end = place + 1,
                    _ => batches.push(Batch { piece, level, instances: place..place + 1 }),
                }
            }
        }
        // Who has fingers has more bones than the others. All of theirs follow after those.
        let mut more = Vec::new();
        for (data, it) in data.iter_mut().zip(&self.passers.walkers) {
            let held = &self.held[it.look];
            if let Some(fingers) = &held.fingers {
                if more.is_empty() {
                    more.extend(&self.passers.bones);
                }
                data.first[0] = more.len() as u32;
                fingers.follow(&self.passers.bones[it.first..it.first + held.look.bones.len()], &mut more);
            }
        }
        let device = &gpu.device;
        let bones = if more.is_empty() { &self.passers.bones } else { &more };
        let bytes: [&[u8]; 3] = [bytemuck::cast_slice(&data), bytemuck::cast_slice(bones), bytemuck::cast_slice(&order)];
        let lists = [&mut self.walkers, &mut self.bones, &mut self.order];
        let mut grown = false;
        for ((buffer, bytes), label) in lists.into_iter().zip(bytes).zip(["crowd", "bones of the crowd", "order of the crowd"]) {
            if buffer.size() < bytes.len() as u64 {
                *buffer = list::<u8>(device, label, bytes.len().next_power_of_two());
                grown = true;
            }
            gpu.queue.write_buffer(buffer, 0, bytes);
        }
        if grown {
            self.regroup(gpu);
        }
    }

    /// Draws them with the other groups of the pass bound. It puts its own group in
    /// the place of the plants'. Returns whether it did.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, cascade: Option<usize>) -> bool {
        match cascade {
            Some(index) => self.show(pass, &self.batches[1 + index], &self.shadow),
            None => self.show(pass, &self.batches[0], &self.scene),
        }
    }

    /// Draws those that a mirror shows, with its own view bound.
    pub fn draw_mirrored(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        self.show(pass, &self.batches[1 + CASCADES], &self.mirror)
    }

    /// Draws those in the light of a lamp into the map of its shadows, with its view bound
    /// in place of the sun's.
    pub fn draw_lamp_shadow(&self, pass: &mut wgpu::RenderPass<'_>, lamp: usize) -> bool {
        self.show(pass, &self.batches[2 + CASCADES + lamp], &self.shadow)
    }

    fn show(&self, pass: &mut wgpu::RenderPass<'_>, batches: &[Batch], pipeline: &wgpu::RenderPipeline) -> bool {
        let (Some(corners), Some(indices)) = (&self.corners, &self.indices) else { return false };
        if batches.is_empty() {
            return false;
        }
        pass.set_bind_group(3, &self.group, &[]);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_pipeline(pipeline);
        for it in batches {
            let piece = &self.pieces[it.piece];
            let [from, to] = piece.levels[it.level];
            if to > from {
                pass.draw_indexed(from..to, piece.corners as i32, it.instances.clone());
            }
        }
        true
    }

    pub fn movers(&self) -> &[Mover] {
        &self.movers
    }

    /// Whether anybody has moved since the frame before, if only to breathe.
    pub fn moved(&self) -> bool {
        self.moved
    }

    /// After one of the things that all share was replaced.
    fn regroup(&mut self, gpu: &Gpu) {
        let lists = [&self.walkers, &self.bones, &self.order, &self.moves];
        self.group = group(&gpu.device, &self.layout, lists, &self.pictures, &self.sampler);
    }
}

const ARRAY: wgpu::TextureViewDescriptor<'static> = wgpu::TextureViewDescriptor {
    label: Some("people in the streets"),
    format: None,
    dimension: Some(wgpu::TextureViewDimension::D2Array),
    usage: None,
    aspect: wgpu::TextureAspect::All,
    base_mip_level: 0,
    mip_level_count: None,
    base_array_layer: 0,
    array_layer_count: None,
};

fn pictures(gpu: &Gpu, format: wgpu::TextureFormat, [width, height]: [u32; 2], count: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("people in the streets"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: count },
        mip_level_count: width.max(height).ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn list<T>(device: &wgpu::Device, label: &str, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (count * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use wgpu::ShaderStages;
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let list = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only: true },
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let pictures = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("crowd"),
        entries: &[
            entry(0, ShaderStages::VERTEX_FRAGMENT, list),
            entry(1, ShaderStages::VERTEX_FRAGMENT, list),
            entry(2, ShaderStages::VERTEX, list),
            entry(3, ShaderStages::VERTEX, list),
            entry(4, ShaderStages::FRAGMENT, pictures),
            entry(5, ShaderStages::FRAGMENT, pictures),
            entry(6, ShaderStages::FRAGMENT, pictures),
            entry(7, ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ],
    })
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    lists: [&wgpu::Buffer; 4],
    pictures: &[wgpu::TextureView; 3],
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let lists = lists.into_iter().map(|it| it.as_entire_binding());
    let resources = lists.chain(pictures.iter().map(wgpu::BindingResource::TextureView)).chain([wgpu::BindingResource::Sampler(sampler)]);
    let entries: Vec<_> =
        (0..).zip(resources).map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("crowd"), layout, entries: &entries })
}

#[cfg(test)]
mod tests {
    use studio_assets::crowd::Face;

    use super::*;

    #[test]
    fn whoever_walks_meets_the_wind_less_their_own_way() {
        let wind = Wind::at(40.0, 0.0);
        let place = vec3(1150.0, 3.0, -2240.0);
        // Two metres a second to the east, 30 times a second.
        let passed = 1.0 / 30.0;
        let step = vec3(2.0 * passed, 0.0, 0.0);
        let somebody = Walker {
            look: 0,
            clothes: Default::default(),
            face: Face::default(),
            now: Mat4::from_translation(place),
            before: Mat4::from_translation(place - step),
            first: 0,
            lies: false,
            rides: false,
            sheltered: false,
            phone: None,
        };
        let air = |it: &Walker| {
            let air = air_of(it, &wind, passed);
            air.truncate() * air.w
        };
        let blows = wind.velocity(vec2(place.x, place.z));
        let blows = vec3(blows.x, 0.0, blows.y);
        let goes = vec3(2.0, 0.0, 0.0);
        assert!((air(&somebody) - (blows - goes)).length() < 0.02);
        assert!((air(&Walker { sheltered: true, ..somebody.clone() }) + goes).length() < 0.02, "in a room there is only their own way");
        assert_eq!(air(&Walker { rides: true, ..somebody.clone() }), Vec3::ZERO, "a car takes its air along");
        let put = Walker { before: Mat4::from_translation(place - 300.0 * Vec3::X), ..somebody };
        assert!((air(&put) - blows).length() < 0.02, "whoever is put somewhere has not flown there");
    }
}
