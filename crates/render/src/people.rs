//! People. Everybody from the library lies on the GPU once, in versions of
//! different fineness. Each of those who are drawn brings the bones that hold them:
//! see people.wgsl. Whoever wears garments of the wardrobe consists of several meshes on the
//! same bones: the body, without what is hidden, and each of the garments.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4, vec3, vec4};
use studio_assets::Format;
use studio_assets::people::wardrobe::{self, Garment, Under, Wardrobe};
use studio_assets::people::{self, Carried, Corner, Drape, FINENESS, Joint, LEVELS, Model, PersonPose, Rig, SIDE};
use studio_core::Gpu;
use wgpu::util::DeviceExt;

use crate::actors::Mover;
use crate::frame::{Map, Volume};
use crate::marks;
use crate::plants::Targets;

/// A box around somebody in their own frame, whatever they do. It begins a little
/// above the ground, which does not move along with them.
const AROUND: (Vec3, Vec3) = (vec3(-0.8, 0.03, -0.95), vec3(0.8, 2.2, 0.95));
/// Nobody throws a shadow into a map whose texels are wider than this, in metres.
pub const COARSEST_SHADOW: f32 = 0.30;

/// By how many steps a version of somebody is coarser than the one for the eye that throws the
/// shadows into a map with such texels. Up close it is the same one: a coarser one sits differently
/// on the skin, and casts a shadow there that the sun should reach.
pub fn coarser_for(texel: f32) -> usize {
    usize::from(texel > 0.035) + usize::from(texel > 0.15)
}

/// What goes its own way while the body stays where it is, and how much room a box around it has
/// for hairs and for fingers that bend. The blending of frames has to know, or whoever turns
/// their head would have a face without pores.
const LIMBS: [(&str, f32); 3] = [("Head", 0.012), ("LeftHand", 0.05), ("RightHand", 0.05)];

/// How many cells the table of random numbers has to each side. Matches people.wgsl.
const CHANCES: u32 = 256;

/// How far a whole smile parts the lips, as a share of a mouth that is wide open.
const PARTED: f32 = 0.3;

/// A hair lets through what is behind it where it is narrower than a pixel. The alpha of the
/// picture tells other things, and there it says [`marks::BODY`].
const LETS_THROUGH: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Constant,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
};

/// The two halves of everybody: what is solid, and hairs.
const SOLID: usize = 0;
const HAIRS: usize = 1;

/// Matches `Person` in people.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct PersonData {
    place: Mat4,
    /// Where their bones begin, how many of the corners go along with the face now, how many
    /// pixels a metre fills that is one metre away, as the bits of an `f32`, and what has
    /// happened to their skin, with a byte for each number of `PersonPose::worn` and a last one
    /// for whether they wear a helmet.
    first: [u32; 4],
    /// How much the face does of each of `studio_assets::people::SHAPES`.
    face: [Vec4; 2],
    /// Where the eyes look, how far they are shut, and how far the mouth is open.
    eyes: Vec4,
    /// Which way the air goes that comes at them, and how many metres a second.
    air: Vec4,
    /// `Drape::lags`.
    lags: [Vec4; 3],
}

/// So many garments, their cuts, and bodies below them stay on the GPU although nobody wears them any more:
/// whoever chooses between some puts them on again and again.
const PUT_ASIDE: [usize; 3] = [8, 6, 3];

/// A mesh with its picture on the GPU.
#[derive(Clone)]
struct Mesh {
    corners: wgpu::Buffer,
    /// How the first corners go along with the face, and how many these are.
    faces: wgpu::Buffer,
    moving: u32,
    indices: wgpu::Buffer,
    /// The two halves of each version.
    levels: Vec<[Range<u32>; 2]>,
    skin: wgpu::TextureView,
    /// With the lists that all share. It is made anew when those grow.
    group: wgpu::BindGroup,
}

/// Somebody from the library.
struct Held {
    mesh: Mesh,
    rig: Arc<Rig>,
    /// The bones of [`LIMBS`], and boxes around what they hold at rest.
    limbs: Vec<(usize, Vec3, Vec3)>,
}

/// What can be put on. Each thing comes from the disk when somebody first wears it.
struct Dressing {
    wardrobe: Wardrobe,
    /// The body with nothing on, and its skin.
    body: Option<(Model, wgpu::TextureView)>,
    /// With what each does to the body below.
    cuts: HashMap<usize, (Mesh, Vec<Under>)>,
    /// Those that are cuts with a picture.
    garments: HashMap<usize, Mesh>,
    /// What is left of the body below each mix of cuts.
    bodies: HashMap<Vec<usize>, Mesh>,
}

/// What all groups have in common.
struct Shared {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    chances: wgpu::TextureView,
    people: wgpu::Buffer,
    bones: wgpu::Buffer,
}

pub struct People {
    shared: Shared,
    /// For the two halves.
    scene: [wgpu::RenderPipeline; 2],
    mirror: [wgpu::RenderPipeline; 2],
    shadow: wgpu::RenderPipeline,
    held: Vec<Held>,
    dressing: Option<Dressing>,
    /// Who is drawn, and which version of them.
    poses: Vec<PersonPose>,
    levels: Vec<usize>,
    movers: Vec<Mover>,
    limbs: Vec<Mover>,
    /// Whether anybody has moved since the frame before, if only to breathe.
    moved: bool,
}

impl People {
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
        let (scene, shadow) = (groups("people", light), groups("shadows of people", nothing));
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/marks.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/noise.wgsl",
            "shaders/drape.wgsl",
            "shaders/people.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("people"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let corners = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Snorm16x4, 2 => Unorm16x2, 3 => Uint8x4, 4 => Unorm8x4, 5 => Uint8x4
            ],
        })];
        let pipeline = |label, layout, vertex, fragment: Option<&str>, front_face, blend, compare, bias, samples| {
            let write_mask = wgpu::ColorWrites::ALL;
            let colours = [Some(wgpu::ColorTargetState { format: targets.light, blend, write_mask })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &corners,
                },
                // One sees into sleeves, and hairs have no back.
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
        // A mirror swaps left and right, and with that what goes around which way.
        use wgpu::FrontFace::{Ccw, Cw};
        let shown = |label, fragment, front_face| {
            [None, Some(LETS_THROUGH)].map(|blend| {
                pipeline(label, &scene, "walk", Some(fragment), front_face, blend, Greater, Default::default(), targets.samples)
            })
        };
        Self {
            scene: shown("people", "shade_person", Ccw),
            mirror: shown("people in a mirror", "shade_person_mirrored", Cw),
            shadow: pipeline("shadows of people", &shadow, "walk_shadow", None, Ccw, None, Less, shadow_bias, 1),
            shared: Shared {
                layout,
                sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("people"),
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    anisotropy_clamp: 8,
                    ..Default::default()
                }),
                chances: chances(gpu),
                people: list::<PersonData>(device, "people", 4),
                bones: list::<[Vec4; 2]>(device, "bones", 256),
            },
            held: Vec::new(),
            dressing: None,
            poses: Vec::new(),
            levels: Vec::new(),
            movers: Vec::new(),
            limbs: Vec::new(),
            moved: false,
        }
    }

    /// Takes in everybody from the library. Without one there is nobody.
    pub fn load(&mut self, gpu: &Gpu, library: &Path) -> Result<(), String> {
        let folks = people::open(&library.join(people::FILE))?;
        self.clear();
        self.held.clear();
        for it in folks {
            let mesh = self.shared.mesh(gpu, &it.model, skin(gpu, (SIDE, &it.skin))?);
            self.held.push(Held { mesh, limbs: limbs(&it.rig, &it.model.corners), rig: it.rig });
        }
        // The garments are all made for the first of them.
        let wardrobe = Wardrobe::open(&library.join(wardrobe::FILE), self.held.first().map_or(0, |it| it.rig.bones.len()))?;
        self.dressing = wardrobe.map(|wardrobe| Dressing { wardrobe, body: None, cuts: HashMap::new(), garments: HashMap::new(), bodies: HashMap::new() });
        Ok(())
    }

    /// All that can be put on, in the order that `PersonPose::clothes` counts in.
    pub fn garments(&self) -> &[Garment] {
        self.dressing.as_ref().map_or(&[], |it| it.wardrobe.garments())
    }

    /// The bones and moves of everybody, by the numbers that poses know them by.
    pub fn rigs(&self) -> Vec<Arc<Rig>> {
        self.held.iter().map(|it| it.rig.clone()).collect()
    }

    /// Replaces who is drawn.
    pub fn set(&mut self, poses: &[PersonPose]) {
        let known = |it: &&PersonPose| self.held.get(it.model).is_some_and(|held| held.rig.bones.len() == it.bones.len());
        let poses: Vec<PersonPose> = poses.iter().filter(known).cloned().collect();
        let same = |now: &PersonPose, before: &PersonPose| {
            now.bones == before.bones && now.now == now.before && (now.hat, now.dyed, now.unseen) == (before.hat, before.dyed, before.unseen) && now.clothes == before.clothes && doing(now) == doing(before) && now.cloth == before.cloth && now.cloth.air == Vec3::ZERO
        };
        self.moved = poses.len() != self.poses.len() || !poses.iter().zip(&self.poses).all(|(now, before)| same(now, before));
        self.movers.clear();
        self.limbs.clear();
        for (index, it) in poses.iter().enumerate().filter(|(_, it)| !it.unseen) {
            if let Some(before) = self.poses.get(index).filter(|before| before.model == it.model) {
                self.limbs.extend(self.held[it.model].limbs.iter().map(|&(bone, low, high)| {
                    let held = |by: Mat4, pose: &PersonPose| by * Joint::of(pose.bones[bone]).matrix();
                    Mover { now: held(it.now, it), before: held(it.before, before), low, high }
                }));
            }
            let (low, high) = AROUND;
            self.movers.push(Mover { now: it.now, before: it.before, low, high });
        }
        self.poses = poses;
    }

    pub fn clear(&mut self) {
        self.poses.clear();
        self.movers.clear();
        self.limbs.clear();
        self.moved = false;
    }

    /// Brings them to the GPU for a frame, seen from `eye`. A metre that is one metre
    /// away fills `pixels` of the picture.
    pub fn follow(&mut self, gpu: &Gpu, eye: Vec3, pixels: f32) {
        self.levels.clear();
        if self.poses.is_empty() {
            return;
        }
        self.dress(gpu);
        let (mut people, mut bones) = (Vec::new(), Vec::<[Vec4; 2]>::new());
        for it in &self.poses {
            let (face, eyes) = doing(it);
            let moving = if face == [Vec4::ZERO; 2] { 0 } else { self.body(it).moving };
            let [wet, bruise, mud] = it.worn.to_array().map(|n| (n.clamp(0.0, 1.0) * 255.0).round() as u8);
            let flags = u8::from(it.hat) | (u8::from(it.dyed) << 1);
            let worn = u32::from_le_bytes([wet, bruise, mud, flags]);
            let Drape { air, lags } = it.cloth;
            people.push(PersonData {
                place: it.now,
                first: [bones.len() as u32, moving, pixels.to_bits(), worn],
                face,
                eyes,
                air: air.normalize_or_zero().extend(air.length()),
                lags: lags.map(|it| it.extend(0.0)),
            });
            bones.extend(&it.bones);
            let (low, high) = AROUND;
            let own = it.now.inverse().transform_point3(eye);
            let fine = pixels / own.distance(own.clamp(low * 0.4, high * vec3(0.4, 0.85, 0.4))).max(0.1);
            self.levels.push(FINENESS.iter().filter(|&&it| fine < it).count());
        }
        let (one, two): (&[u8], &[u8]) = (bytemuck::cast_slice(&people), bytemuck::cast_slice(&bones));
        let shared = &mut self.shared;
        if shared.people.size() < one.len() as u64 || shared.bones.size() < two.len() as u64 {
            shared.people = list::<PersonData>(&gpu.device, "people", people.len().next_power_of_two());
            shared.bones = list::<[Vec4; 2]>(&gpu.device, "bones", bones.len().next_power_of_two());
            let worn = self.dressing.iter_mut().flat_map(|it| it.cuts.values_mut().map(|it| &mut it.0).chain(it.garments.values_mut()).chain(it.bodies.values_mut()));
            for it in self.held.iter_mut().map(|it| &mut it.mesh).chain(worn) {
                it.group = shared.group(&gpu.device, &it.skin, &it.faces);
            }
        }
        gpu.queue.write_buffer(&shared.people, 0, one);
        gpu.queue.write_buffer(&shared.bones, 0, two);
    }

    /// Brings to the GPU what they wear, and what is left of the bodies below. If that cannot be read
    /// they all have on what they came with.
    fn dress(&mut self, gpu: &Gpu) {
        let Some(it) = &mut self.dressing else {
            return self.poses.iter_mut().for_each(|it| it.clothes.clear());
        };
        it.put_aside(self.poses.iter().map(|it| it.clothes.as_slice()));
        let poses = self.poses.iter().filter(|it| !it.clothes.is_empty());
        if let Err(problem) = poses.into_iter().try_for_each(|pose| it.put_on(gpu, &self.shared, &pose.clothes)) {
            eprintln!("Nobody can change clothes: {problem}");
            self.dressing = None;
            self.poses.iter_mut().for_each(|it| it.clothes.clear());
        }
    }

    /// The mesh with somebody's face.
    fn body(&self, it: &PersonPose) -> &Mesh {
        let below = self.dressing.as_ref().and_then(|all| all.bodies.get(&all.cuts_of(&it.clothes)));
        below.unwrap_or(&self.held[it.model].mesh)
    }

    /// All that somebody consists of.
    fn meshes<'a>(&'a self, it: &'a PersonPose) -> impl Iterator<Item = &'a Mesh> {
        let clothes = it.clothes.iter().filter_map(|worn| self.dressing.as_ref()?.garments.get(worn));
        std::iter::once(self.body(it)).chain(clothes)
    }

    /// Draws them without their hairs, with the other groups of the pass bound, or all of them into a
    /// shadow map. It puts its own group in the place of the plants'. Returns whether it did.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume, map: Option<Map>) -> bool {
        let Some(map) = map else { return self.show(pass, seen, (&self.scene[SOLID], false), &[(0, SOLID)], 0) };
        if map.texel > COARSEST_SHADOW {
            return false;
        }
        let coarser = coarser_for(map.texel);
        self.show(pass, seen, (&self.shadow, true), &[(coarser, SOLID), (coarser + 1, HAIRS)], map.index)
    }

    /// Draws their hairs, once all that may be behind them is there.
    pub fn draw_hairs(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume) {
        self.show(pass, seen, (&self.scene[HAIRS], false), &[(0, HAIRS)], 0);
    }

    /// Draws those that a mirror shows, with its own view bound.
    pub fn draw_mirrored(&self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume) {
        for half in [SOLID, HAIRS] {
            self.show(pass, seen, (&self.mirror[half], true), &[(0, half)], 0);
        }
    }

    /// Of everybody one half or both, each in a version that is so much coarser than the one for the
    /// eye. Next to the pipeline is whether that shows those who are unseen, too.
    fn show(
        &self, pass: &mut wgpu::RenderPass<'_>, seen: &Volume, (pipeline, all): (&wgpu::RenderPipeline, bool), halves: &[(usize, usize)], cascade: u32,
    ) -> bool {
        let mut drawn = false;
        for (index, (it, &level)) in self.poses.iter().zip(&self.levels).enumerate() {
            let (low, high) = crate::cars::around(&it.now, AROUND.0, AROUND.1);
            if it.unseen && !all || !seen.touches(low, high) {
                continue;
            }
            if !drawn {
                pass.set_pipeline(pipeline);
                pass.set_blend_constant(marks::BODY);
                drawn = true;
            }
            let instance = (index as u32) << 3 | cascade;
            for mesh in self.meshes(it) {
                pass.set_bind_group(3, &mesh.group, &[]);
                pass.set_vertex_buffer(0, mesh.corners.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                for &(coarser, half) in halves {
                    let level = (level + coarser).min(LEVELS - 1);
                    pass.draw_indexed(mesh.levels[level][half].clone(), 0, instance..instance + 1);
                }
            }
        }
        drawn
    }

    pub fn movers(&self) -> &[Mover] {
        &self.movers
    }

    /// Heads and hands, which move on their own. In the boxes around them only bodies go along.
    pub fn limbs(&self) -> &[Mover] {
        &self.limbs
    }

    pub fn moved(&self) -> bool {
        self.moved
    }
}

impl Dressing {
    /// Which cuts these garments are.
    fn cuts_of(&self, clothes: &[usize]) -> Vec<usize> {
        clothes.iter().filter_map(|&it| self.wardrobe.cut_of(it).ok()).collect()
    }

    /// Forgets what nobody wears, once there is much of that. `worn` is what everybody has on.
    fn put_aside<'a>(&mut self, worn: impl Iterator<Item = &'a [usize]>) {
        let [garments, cuts, bodies] = PUT_ASIDE;
        if self.garments.len() <= garments && self.cuts.len() <= cuts && self.bodies.len() <= bodies {
            return;
        }
        let worn: Vec<(&[usize], Vec<usize>)> = worn.map(|it| (it, self.cuts_of(it))).collect();
        if self.garments.len() > garments {
            self.garments.retain(|garment, _| worn.iter().any(|it| it.0.contains(garment)));
        }
        if self.cuts.len() > cuts {
            self.cuts.retain(|cut, _| worn.iter().any(|it| it.1.contains(cut)));
        }
        if self.bodies.len() > bodies {
            self.bodies.retain(|cuts, _| worn.iter().any(|it| it.1 == *cuts));
        }
    }

    /// Makes sure that these garments are on the GPU, and the body as it is below them.
    fn put_on(&mut self, gpu: &Gpu, shared: &Shared, clothes: &[usize]) -> Result<(), String> {
        let cuts = clothes.iter().map(|&it| self.wardrobe.cut_of(it)).collect::<Result<Vec<usize>, String>>()?;
        if self.bodies.contains_key(&cuts) && clothes.iter().all(|it| self.garments.contains_key(it)) {
            return Ok(());
        }
        if self.body.is_none() {
            let (model, (side, picture)) = self.wardrobe.body()?;
            self.body = Some((model, skin(gpu, (side, &picture))?));
        }
        let Some((body, bare)) = &self.body else { return Ok(()) };
        for (&garment, &cut) in clothes.iter().zip(&cuts) {
            if let Entry::Vacant(place) = self.cuts.entry(cut) {
                let (model, under) = self.wardrobe.cut(cut, body.corners.len())?;
                place.insert((shared.mesh(gpu, &model, bare.clone()), under));
            }
            if let Entry::Vacant(place) = self.garments.entry(garment) {
                let mesh = &self.cuts[&cut].0;
                // Without a picture it looks the same with any.
                let picture = self.wardrobe.picture(garment)?;
                let picture = picture.map_or_else(|| Ok(bare.clone()), |(side, it)| skin(gpu, (side, &it)))?;
                place.insert(Mesh { group: shared.group(&gpu.device, &picture, &mesh.faces), skin: picture, ..mesh.clone() });
            }
        }
        if !self.bodies.contains_key(&cuts) {
            let below = body.below(cuts.iter().map(|it| self.cuts[it].1.as_slice()));
            self.bodies.insert(cuts, shared.mesh(gpu, &below, bare.clone()));
        }
        Ok(())
    }
}

impl Shared {
    fn mesh(&self, gpu: &Gpu, model: &Model, skin: wgpu::TextureView) -> Mesh {
        let buffer = |bytes: &[u8], usage| {
            let label = Some("person");
            gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label, contents: bytes, usage })
        };
        // A buffer may not be empty.
        let still = [Carried::default()];
        let faces: &[Carried] = if model.faces.is_empty() { &still } else { &model.faces };
        let faces = buffer(bytemuck::cast_slice(faces), wgpu::BufferUsages::STORAGE);
        Mesh {
            corners: buffer(bytemuck::cast_slice(&model.corners), wgpu::BufferUsages::VERTEX),
            indices: buffer(bytemuck::cast_slice(&model.indices), wgpu::BufferUsages::INDEX),
            levels: model.levels.iter().map(|level| halves(model, level)).collect(),
            group: self.group(&gpu.device, &skin, &faces),
            skin,
            faces,
            moving: model.faces.len() as u32,
        }
    }

    fn group(&self, device: &wgpu::Device, skin: &wgpu::TextureView, faces: &wgpu::Buffer) -> wgpu::BindGroup {
        let resources = [
            self.people.as_entire_binding(),
            self.bones.as_entire_binding(),
            wgpu::BindingResource::TextureView(skin),
            wgpu::BindingResource::Sampler(&self.sampler),
            faces.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.chances),
        ];
        let entries: Vec<_> =
            (0..).zip(resources).map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }).collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("people"), layout: &self.layout, entries: &entries })
    }
}

/// A picture of skin or cloth on the GPU, from how many pixels it has to each side and its compressed blocks.
fn skin(gpu: &Gpu, (side, blocks): (u32, &[u8])) -> Result<wgpu::TextureView, String> {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("skin"),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        mip_level_count: side.ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bc7RgbaUnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    crate::surfaces::upload(gpu, &texture, 0, Format::Colour, blocks)?;
    Ok(texture.create_view(&Default::default()))
}

/// Which indices of a version are those of what is solid, and which those of hairs.
fn halves(model: &Model, level: &Range<u32>) -> [Range<u32>; 2] {
    let own = &model.indices[level.start as usize..level.end as usize];
    let solid = own.partition_point(|&it| !people::stuff::is_strand(model.corners[it as usize].look[0]));
    let middle = level.start + solid as u32;
    [level.start..middle, middle..level.end]
}

/// Where the bones of [`LIMBS`] are in the list, and boxes around what they hold at rest.
fn limbs(rig: &Rig, corners: &[Corner]) -> Vec<(usize, Vec3, Vec3)> {
    let around = |&(name, room): &(&str, f32)| {
        let own = |it: &&Corner| {
            let bone = &rig.bones[usize::from(it.bones[0])].name;
            it.weights[0] > 127 && bone.rsplit(':').next().is_some_and(|it| it.starts_with(name))
        };
        let mut places = corners.iter().filter(own).map(|it| Vec3::from(it.position));
        let first = places.next()?;
        let (low, high) = places.fold((first, first), |(low, high), it| (low.min(it), high.max(it)));
        Some((rig.bone(name)?, low - room, high + room))
    };
    LIMBS.iter().filter_map(around).collect()
}

/// How much somebody's face does of each of `studio_assets::people::SHAPES`, and what their eyes
/// and their mouth do besides. What nobody could see is exactly zero, so that it costs nothing.
fn doing(it: &PersonPose) -> ([Vec4; 2], Vec4) {
    let face = it.face;
    let (smile, sad) = (face.smile.max(0.0), (-face.smile).max(0.0));
    let (raise, knit) = (face.brows.max(0.0), (-face.brows).max(0.0));
    // The upper lids go down with the eyes, and up a little with the brows. Smiles, tears and anger
    // make the eyes narrower.
    let lids = (-1.1 * it.gaze.y).clamp(-0.12, 0.55) - 0.10 * raise + 0.10 * sad + 0.13 * smile + 0.08 * knit;
    let shut = if face.shut >= 1.0 { 1.0 } else { (face.shut + lids * (1.0 - face.shut)).clamp(-0.15, 1.0) };
    // Lips that are drawn apart lie on the teeth, and closer still in a smile.
    let round = if it.lips < 0.0 { 0.6 * it.lips * (1.0 - 0.8 * smile.min(1.0)) } else { it.lips };
    let shapes = [[shut, shut * shut, face.open, smile], [sad, raise, knit, round]];
    let seen = |it: f32| if it.abs() < 0.002 { 0.0 } else { it };
    // A smile parts the lips as well, and lets light in between them.
    let parted = face.open.max(PARTED * smile.min(1.0));
    (shapes.map(|four| Vec4::from_array(four.map(seen))), vec4(it.gaze.x, it.gaze.y, shut, parted))
}

fn list<T>(device: &wgpu::Device, label: &str, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (count * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A table of what `hash` in noise.wgsl says: in each place the number of a cell, and those of the
/// cells to its right, below it, and below that one.
fn chances(gpu: &Gpu) -> wgpu::TextureView {
    let hash = |x: u32, y: u32| {
        let [mut x, mut y] = [x, y].map(|it| (it % CHANCES).wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
        x = x.wrapping_add(y.wrapping_mul(1_664_525));
        y = y.wrapping_add(x.wrapping_mul(1_664_525));
        (x, y) = (x ^ (x >> 16), y ^ (y >> 16));
        x = x.wrapping_add(y.wrapping_mul(1_664_525));
        ((x ^ (x >> 16)) >> 24) as u8
    };
    let cells = (0..CHANCES * CHANCES).map(|it| (it % CHANCES, it / CHANCES));
    let numbers: Vec<u8> = cells.flat_map(|(x, y)| [hash(x, y), hash(x + 1, y), hash(x, y + 1), hash(x + 1, y + 1)]).collect();
    let about = wgpu::TextureDescriptor {
        label: Some("chances"),
        size: wgpu::Extent3d { width: CHANCES, height: CHANCES, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    gpu.device.create_texture_with_data(&gpu.queue, &about, Default::default(), &numbers).create_view(&Default::default())
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use wgpu::ShaderStages;
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let list = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Storage { read_only: true },
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let picture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("people"),
        entries: &[
            entry(0, ShaderStages::VERTEX, list),
            entry(1, ShaderStages::VERTEX, list),
            entry(2, ShaderStages::FRAGMENT, picture),
            entry(3, ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(4, ShaderStages::VERTEX, list),
            entry(5, ShaderStages::FRAGMENT, picture),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, vec2};
    use studio_assets::crowd::Face;

    #[test]
    fn a_face_at_rest_does_nothing() {
        let still = PersonPose {
            model: 0,
            now: Mat4::IDENTITY,
            before: Mat4::IDENTITY,
            bones: Vec::new(),
            face: Face::default(),
            gaze: Vec2::ZERO,
            lips: 0.0,
            worn: Vec3::ZERO,
            hat: false,
            dyed: false,
            unseen: false,
            cloth: Drape::default(),
            clothes: Vec::new(),
        };
        assert_eq!(doing(&still), ([Vec4::ZERO; 2], Vec4::ZERO));
        // Whoever sleeps has shut eyes, wherever they look.
        let asleep = PersonPose { face: Face { shut: 1.0, brows: 1.0, ..Face::default() }, gaze: vec2(0.0, 0.4), ..still.clone() };
        assert_eq!(doing(&asleep).0[0].x, 1.0);
        let down = PersonPose { gaze: vec2(0.0, -0.3), ..still };
        assert!(doing(&down).0[0].x > 0.2, "the lids go down with the eyes");
    }
}
