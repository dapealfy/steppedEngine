//! The night club. Whoever comes near one gets all of it: what stands in its rooms, its
//! pictures, and the light that Blender worked out for its lamps, which also falls on the
//! people in it. See club.wgsl, light.wgsl and scripts/club. A town has only its walls and
//! roofs, which lie a little inside of what is drawn here.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4, vec2, vec3};
use studio_assets::Format;
use studio_assets::club::{AIR, Club as Library, Corner, Group, ROOMS, SIDES, Step, VIEW};
use studio_core::{BuildingKind, Gpu};
use studio_town::Settled;
use studio_town::club::{CINEMA, HALL, OUTSIDE, Part, Stand, plan, room_of, seen_from};
use wgpu::util::DeviceExt;

use crate::frame::{Cascade, Volume};
use crate::glasses::{Glasses, LAYOUTS};
use crate::mirrors::{Mirrored, PANES};
use crate::plants::Targets;

/// Whoever is this close to a club gets it, and whoever is this far away loses it again,
/// in metres.
const COMES: f32 = 380.0;
const GOES: f32 = 560.0;
/// It is drawn up to this distance. Further away its walls in the town will do.
const SHOWN: f32 = 260.0;
/// How far one sees things of each size, in metres.
const SEEN: [f32; 4] = [SHOWN, 75.0, 30.0, 12.0];
/// Lamps in each room that show in what is polished. Matches club.wgsl.
const BULBS: usize = 12;
/// As many materials as club.wgsl has room for.
const STUFFS: usize = 256;

/// Matches `Club` in light.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct ClubData {
    origin: Vec4,
    right: Vec4,
    into: Vec4,
    low: Vec4,
    step: Vec4,
    count: Vec4,
    wash: [Vec4; 2],
    ball: Vec4,
    party: Vec4,
    heads: [[Vec4; 3]; 7],
    wall: Vec4,
    panes: [Vec4; PANES],
}

/// Matches `ClubRoom` in club.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct RoomData {
    low: Vec4,
    high: Vec4,
    eye: Vec4,
}

/// Matches `ClubStuff` in club.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct StuffData {
    pictures: Vec4,
    nature: Vec4,
}

/// Matches `Bulb` in club.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct BulbData {
    at: Vec4,
    light: Vec4,
    way: Vec4,
}

/// The club on the GPU.
struct Held {
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    groups: Vec<Group>,
    group: wgpu::BindGroup,
    low: Vec3,
    step: Vec3,
}

pub struct Club {
    layout: wgpu::BindGroupLayout,
    solid: wgpu::RenderPipeline,
    cut: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    /// What people hold in their hands, what of that is clear, and how it looks in a mirror.
    in_hands: [wgpu::RenderPipeline; 3],
    glasses: Glasses,
    sampler: wgpu::Sampler,
    /// What light.wgsl has to know: where the club is, and what its lamps do.
    pub uniform: wgpu::Buffer,
    /// The light in its air.
    air: [wgpu::Texture; 2],
    library: Option<PathBuf>,
    held: Option<Held>,
    coming: Option<JoinHandle<Result<Held, String>>>,
    stand: Option<Stand>,
    /// The groups in this frame's picture, the closest first, and the sheets of glass, the
    /// furthest first.
    drawn: Vec<usize>,
    panes: Vec<usize>,
    /// Those that may throw shadows outside.
    casting: Vec<usize>,
    /// Nothing outside of its walls can be seen.
    closed: bool,
    /// The camera is in one of its rooms, and not just in its garden.
    indoors: bool,
    /// Its lamps have changed since the frame before.
    lively: bool,
    /// Beats of the music, if there is any.
    beat: Option<f32>,
    /// How one sees people in its mirrors, if one of them is in the picture.
    mirrored: Option<Mirrored>,
}

impl Club {
    /// The layouts are those of the frame, the maps of the terrain, the light, and what
    /// stands in its place in shadow passes. `uniform` and `air` are part of the light:
    /// see [`Club::light`].
    pub fn new(gpu: &Gpu, [frame, terrain, light, nothing]: [&wgpu::BindGroupLayout; 4], (uniform, air): (wgpu::Buffer, [wgpu::Texture; 2]), targets: &Targets<'_>) -> Self {
        let device = &gpu.device;
        let layout = layout(device);
        let groups = |label, third| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(frame), Some(terrain), Some(third), Some(&layout)],
                immediate_size: 0,
            })
        };
        let (scene, shadows) = (groups("club", light), groups("shadows of the club", nothing));
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/marks.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/club.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("club"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let corners = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Snorm8x4, 2 => Float32x2, 3 => Unorm16x4, 4 => Unorm8x4, 5 => Uint8x4, 6 => Unorm8x4
            ],
        })];
        let pipeline = |label, layout, (vertex, corners): (_, &[Option<wgpu::VertexBufferLayout<'_>>]), fragment: Option<(&str, wgpu::ColorTargetState)>, depth, cull, samples| {
            let colours = fragment.map(|(entry, target)| (entry, [Some(target)]));
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: corners,
                },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: Some(depth),
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: colours.as_ref().map(|(entry, targets)| wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        // The camera's depth is reversed, a shadow map's is not.
        let depth = |write, compare, bias| wgpu::DepthStencilState {
            format: targets.depth,
            depth_write_enabled: Some(write),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias,
        };
        use wgpu::CompareFunction::{Greater, Less};
        let glazed = wgpu::ColorTargetState {
            format: targets.light,
            // Glass covers what lies behind it, but leaves the marks in the alpha alone.
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING.color,
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            write_mask: wgpu::ColorWrites::ALL,
        };
        let back = Some(wgpu::Face::Back);
        let plain = || depth(true, Greater, Default::default());
        let bias = wgpu::DepthBiasState { constant: 1, slope_scale: 1.5, clamp: 0.0 };
        Self {
            in_hands: [
                pipeline("drinks", &scene, ("hold", &LAYOUTS), Some(("shade_held", targets.light.into())), plain(), None, targets.samples),
                pipeline("glasses", &scene, ("hold", &LAYOUTS), Some(("shade_held_glass", glazed.clone())), depth(false, Greater, Default::default()), None, 1),
                pipeline("drinks in a mirror", &scene, ("hold", &LAYOUTS), Some(("shade_held_mirrored", targets.light.into())), plain(), None, targets.samples),
            ],
            glasses: Glasses::new(gpu),
            solid: pipeline("club", &scene, ("stand", &corners), Some(("shade_club", targets.light.into())), plain(), back, targets.samples),
            cut: pipeline("leaves in the club", &scene, ("stand", &corners), Some(("shade_leaves", targets.light.into())), plain(), None, targets.samples),
            glass: pipeline("glass in the club", &scene, ("stand", &corners), Some(("shade_glass", glazed)), depth(false, Greater, Default::default()), None, 1),
            shadow: pipeline("shadows of the club", &shadows, ("stand_shadow", &corners), None, depth(true, Less, bias), None, 1),
            layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("club"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            }),
            uniform,
            air,
            library: None,
            held: None,
            coming: None,
            stand: None,
            drawn: Vec::new(),
            panes: Vec::new(),
            casting: Vec::new(),
            closed: false,
            indoors: false,
            lively: false,
            beat: None,
            mirrored: None,
        }
    }

    /// What it adds to the light that everything is drawn with. Without a club near by all
    /// of it is empty.
    pub fn light(gpu: &Gpu) -> (wgpu::Buffer, [wgpu::Texture; 2]) {
        let uniform = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("club"),
            size: size_of::<ClubData>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let air = [wgpu::TextureFormat::Rgb9e5Ufloat, wgpu::TextureFormat::Rgba8Unorm].map(|format| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("air in the club"),
                size: wgpu::Extent3d { width: 6 * AIR[0], height: AIR[1], depth_or_array_layers: AIR[2] },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        });
        (uniform, air)
    }

    /// Remembers where to find it. It is only read once somebody comes near.
    pub fn load(&mut self, library: &Path) {
        let file = library.join(studio_assets::club::FILE);
        self.library = file.exists().then_some(file);
        (self.held, self.coming) = (None, None);
    }

    /// Follows the camera: loads the club or lets go of it, and finds out what of it one
    /// sees. With `wait` it is there afterwards.
    pub fn follow(&mut self, gpu: &Gpu, settled: &Settled, eye: Vec3, view: &Mat4, (zoom, time, sun): (f32, f32, f32), wait: bool) {
        let clubs = settled.lots.iter().filter(|it| it.kind == BuildingKind::NightClub).map(Stand::of);
        let nearest = clubs.min_by(|a, b| a.away(eye).total_cmp(&b.away(eye)));
        self.stand = nearest.filter(|it| it.away(eye) < if self.held.is_some() { GOES } else { COMES });
        self.drawn.clear();
        self.panes.clear();
        self.casting.clear();
        (self.closed, self.indoors, self.lively) = (false, false, false);
        self.mirrored = None;
        let Some(stand) = self.stand else {
            // One that is still being read is let go of as soon as it is there.
            self.held = None;
            self.coming = self.coming.take().filter(|it| !it.is_finished());
            gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&ClubData::default()));
            return;
        };
        if self.held.is_none() && self.coming.is_none() && let Some(file) = &self.library {
            let (gpu, file, layout, sampler) = (gpu.clone(), file.clone(), self.layout.clone(), self.sampler.clone());
            let (uniform, air) = (self.uniform.clone(), self.air.clone());
            self.coming = Some(std::thread::spawn(move || read(&gpu, &file, &layout, &sampler, &uniform, &air)));
        }
        if self.coming.as_ref().is_some_and(|it| wait || it.is_finished()) {
            let job = self.coming.take().expect("it is there");
            match job.join().unwrap_or_else(|_| Err("the night club can't be read".into())) {
                Ok(held) => self.held = Some(held),
                Err(problem) => {
                    eprintln!("The night club stays empty: {problem}");
                    self.library = None;
                }
            }
        }
        let mut data = self.data(&stand, time, sun);
        let away = stand.away(eye);
        if self.held.is_some() && away < SHOWN * zoom {
            let rooms = self.choose(&stand, eye, view, zoom);
            self.lively = away < 60.0;
            self.glasses.follow(gpu, eye, zoom, |at| room_of(stand.own(at)));
            let room = room_of(stand.own(eye));
            self.indoors = !OUTSIDE.contains(&room);
            // One sees the beams of the moving lamps in the hall and that of the projector
            // from anywhere, but only whoever is in the hall stands in its smoke.
            if rooms[HALL].is_some() || rooms[CINEMA].is_some() {
                data.party.w = if room == HALL { 2.0 } else { 1.0 };
            }
            self.mirrored = Mirrored::seen(&plan().mirrors, &stand, eye, view, &rooms);
            if let Some(it) = &self.mirrored {
                (data.wall, data.panes) = (it.wall, it.panes);
            }
        }
        gpu.queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&data));
    }

    /// Finds out which rooms one sees, and what in them.
    fn choose(&mut self, stand: &Stand, eye: Vec3, view: &Mat4, zoom: f32) -> [Option<Part>; ROOMS] {
        let (own, view) = (stand.own(eye), *view * stand.matrix());
        let rooms = seen_from(own, &view);
        let Some(held) = &self.held else { return rooms };
        self.closed = rooms[0].is_none();
        let volume = Volume::new(view);
        let mut near = Vec::new();
        for (index, group) in held.groups.iter().enumerate() {
            let away = own.distance(own.clamp(group.low, group.high));
            let outside = OUTSIDE.contains(&usize::from(group.room));
            if outside && group.step == Step::Solid && group.size < 2 && away < 60.0 {
                self.casting.push(index);
            }
            if away < SEEN[usize::from(group.size).min(3)] * zoom && shows(group, &view, &volume, &rooms) {
                near.push((away, index));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let glass = |index: &usize| held.groups[*index].step == Step::Glass;
        self.drawn = near.iter().map(|it| it.1).filter(|it| !glass(it)).collect();
        self.panes = near.iter().rev().map(|it| it.1).filter(glass).collect();
        rooms
    }

    /// What its lamps do at a time.
    fn data(&self, stand: &Stand, time: f32, sun: f32) -> ClubData {
        let Some(held) = &self.held else { return ClubData::default() };
        let beats = self.beat.unwrap_or(time * 2.0);
        let since = beats.fract();
        let pulse = (-3.2 * since).exp();
        // Colours that follow each other from bar to bar.
        let hue = |turn: f32| {
            let part = |shift: f32| (0.5 + 0.5 * (std::f32::consts::TAU * (turn + shift)).cos()).powf(1.6);
            vec3(part(0.0), 0.72 * part(0.66), part(0.33))
        };
        let bar = (beats / 8.0).floor();
        let wash = [hue(bar * 0.17 + 0.02) * (0.35 + 0.65 * pulse), hue(bar * 0.23 + 0.45) * (0.45 + 0.55 * (1.0 - since))];
        let heads = std::array::from_fn(|index| {
            if index == 6 {
                let Some(beam) = plan().beams.first() else { return [Vec4::ZERO; 3] };
                let way = beam.to - beam.at;
                let wide = (0.25 * (beam.wide + beam.high)).atan2(way.length());
                // Its picture flickers a little.
                let flicker = 0.85 + 0.15 * (time * 17.0).sin() * (time * 7.3).sin();
                return [beam.at.extend(way.length()), way.normalize().extend(wide.cos()), (vec3(0.62, 0.68, 0.80) * 0.5 * flicker).extend(0.0)];
            }
            let at = plan().heads.get(index).copied().unwrap_or(Vec3::Y * 1000.0);
            let own = index as f32;
            let sway = vec2((time * 0.7 + own * 1.9).sin(), (time * 0.53 + own * 2.7).cos());
            let way = vec3(0.75 * sway.x, -1.0, 0.75 * sway.y).normalize();
            // Every other one rests for some bars.
            let on = if ((bar + own) * 0.37).fract() < 0.7 { 1.0 } else { 0.0 };
            [at.extend(at.y / -way.y), way.extend(0.965), (hue(bar * 0.13 + own * 0.21) * on * (0.6 + 0.4 * pulse)).extend(0.0)]
        });
        ClubData {
            origin: stand.origin.extend(1.0),
            right: stand.right.extend(((sun - 0.02) / 0.13).clamp(0.0, 1.0)),
            into: stand.into.extend(time),
            low: held.low.extend(0.0),
            step: held.step.extend(0.0),
            count: Vec3::from(AIR.map(|it| it as f32)).extend(0.0),
            wash: wash.map(|it| it.extend(0.0)),
            ball: BALL.extend(1.0),
            party: vec4_of((time * 0.012).fract(), since, beats.floor()),
            heads,
            ..Default::default()
        }
    }

    /// Whether its walls hide everything outside.
    pub fn closed(&self) -> bool {
        self.closed
    }

    /// Whether the camera is in one of its rooms, where only lamps give light.
    pub fn indoors(&self) -> bool {
        self.indoors
    }

    /// Whether its lamps move, so that no picture of it is ever finished.
    pub fn is_lively(&self) -> bool {
        self.lively
    }

    /// Expects the groups of the scene pass, and binds its own in place of the last one.
    /// Returns whether it did.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let drew = self.draw_groups(pass, &self.drawn, 0, |step| if step == Step::Cut { &self.cut } else { &self.solid });
        if drew {
            self.glasses.draw(pass, &self.in_hands[0], false);
        }
        drew
    }

    /// How one sees people in its mirrors, if one of them is in the picture.
    pub fn mirrored(&self) -> Option<&Mirrored> {
        self.mirrored.as_ref()
    }

    /// Draws what people hold a second time, for the mirrors.
    pub fn draw_mirrored(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(held) = &self.held {
            pass.set_bind_group(3, &held.group, &[]);
            self.glasses.draw(pass, &self.in_hands[2], false);
        }
    }

    /// How many beats the music has had. Without it the lamps go on by themselves.
    pub fn set_beat(&mut self, beat: Option<f32>) {
        self.beat = beat;
    }

    /// Replaces what is in people's hands.
    pub fn set_glasses(&mut self, held: Vec<(Mat4, studio_assets::crowd::Glass)>) {
        self.glasses.set(held);
    }

    /// Draws the glass over everything else, in the pass of the water.
    pub fn draw_panes(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_groups(pass, &self.panes, 0, |_| &self.glass);
        if let Some(held) = self.held.as_ref().filter(|_| !self.drawn.is_empty()) {
            pass.set_bind_group(3, &held.group, &[]);
            self.glasses.draw(pass, &self.in_hands[1], true);
        }
    }

    /// What stands in the garden and on the roof throws shadows close to the camera.
    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass<'_>, cascade: &Cascade, index: u32) -> bool {
        /// It is only seen from close by, in the maps with texels up to so many metres.
        const COARSEST: f32 = 0.3;
        let (Some(stand), Some(held)) = (&self.stand, &self.held) else { return false };
        if cascade.texel > COARSEST {
            return false;
        }
        let volume = Volume::new(cascade.matrix * stand.matrix());
        let casting: Vec<usize> = self.casting.iter().copied().filter(|&it| volume.touches(held.groups[it].low, held.groups[it].high)).collect();
        self.draw_groups(pass, &casting, index, |_| &self.shadow)
    }

    fn draw_groups<'a>(&'a self, pass: &mut wgpu::RenderPass<'_>, groups: &[usize], instance: u32, pipeline: impl Fn(Step) -> &'a wgpu::RenderPipeline) -> bool {
        let Some(held) = self.held.as_ref().filter(|_| !groups.is_empty()) else { return false };
        pass.set_bind_group(3, &held.group, &[]);
        pass.set_vertex_buffer(0, held.corners.slice(..));
        pass.set_index_buffer(held.indices.slice(..), wgpu::IndexFormat::Uint32);
        // What has holes comes after everything else, which hides most of it.
        for step in [Step::Solid, Step::Cut, Step::Glass] {
            let mut first = true;
            for group in groups.iter().map(|&it| &held.groups[it]).filter(|it| it.step == step) {
                if std::mem::take(&mut first) {
                    pass.set_pipeline(pipeline(step));
                }
                pass.draw_indexed(group.first..group.first + group.count, 0, instance..instance + 1);
            }
        }
        true
    }
}

/// Whether a group may be in a picture that shows a part of each room.
fn shows(group: &Group, view: &Mat4, volume: &Volume, rooms: &[Option<Part>; ROOMS]) -> bool {
    let Some(room) = rooms[usize::from(group.room).min(ROOMS - 1)] else { return false };
    let corners: [Vec3; 8] = std::array::from_fn(|it| {
        Vec3::select(glam::bvec3(it & 1 == 0, it & 2 == 0, it & 4 == 0), group.low, group.high)
    });
    volume.touches(group.low, group.high) && Part::around(&corners, view).and_then(|it| it.both(room)).is_some()
}

/// Where the mirror ball hangs. Matches scripts/club/plan.py.
const BALL: Vec3 = vec3(-2.9, 6.55, 34.0);

fn vec4_of(x: f32, y: f32, z: f32) -> Vec4 {
    vec3(x, y, z).extend(0.0)
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
    let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let texture = |view_dimension| wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension,
        multisampled: false,
    };
    use wgpu::TextureViewDimension::{D2, D2Array};
    let (both, fragment) = (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::ShaderStages::FRAGMENT);
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("club"),
        entries: &[
            entry(0, both, buffer(wgpu::BufferBindingType::Uniform)),
            entry(1, fragment, buffer(wgpu::BufferBindingType::Uniform)),
            entry(2, fragment, buffer(wgpu::BufferBindingType::Storage { read_only: true })),
            entry(3, fragment, texture(D2Array)),
            entry(4, fragment, texture(D2Array)),
            entry(5, fragment, texture(D2Array)),
            entry(6, fragment, texture(D2Array)),
            entry(7, fragment, texture(D2)),
            entry(8, fragment, texture(D2)),
            entry(9, fragment, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            entry(10, fragment, texture(D2Array)),
            entry(11, fragment, buffer(wgpu::BufferBindingType::Uniform)),
        ],
    })
}

/// Reads all of it from the library, on a thread of its own.
fn read(gpu: &Gpu, file: &Path, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, uniform: &wgpu::Buffer, air: &[wgpu::Texture; 2]) -> Result<Held, String> {
    if !gpu.device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
        return Err("this GPU can't read compressed textures".into());
    }
    let mut library = Library::open(file)?;
    let body = library.body()?;
    if body.air.count != AIR || body.stuffs.len() > STUFFS {
        return Err(format!("{} was made by another version of the app", file.display()));
    }
    let buffer = |label, bytes: &[u8], usage| {
        gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: bytes, usage })
    };
    let settle = || {
        // Lets go of the copies, so that not all of them pile up in memory.
        gpu.queue.submit([]);
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|error| error.to_string())
    };
    let corners = buffer("club", bytemuck::cast_slice(&body.corners), wgpu::BufferUsages::VERTEX);
    let indices = buffer("club", bytemuck::cast_slice(&body.indices), wgpu::BufferUsages::INDEX);
    let mut stuffs: Vec<StuffData> = (body.stuffs.iter())
        .map(|it| {
            let place = |it: Option<[u32; 2]>| it.map_or(vec2(-1.0, 0.0), |[stack, layer]| vec2(stack as f32, layer as f32));
            let (colours, surface) = (place(it.colours), place(it.surface));
            StuffData {
                pictures: Vec4::new(colours.x, colours.y, surface.x, surface.y),
                nature: Vec4::new(f32::from(it.kind), it.rough, it.metal, it.relief),
            }
        })
        .collect();
    stuffs.resize(STUFFS, StuffData::zeroed());
    let stuffs = buffer("materials of the club", bytemuck::cast_slice(&stuffs), wgpu::BufferUsages::UNIFORM);
    let bulbs = buffer("lamps in the club", bytemuck::cast_slice(&bulbs()), wgpu::BufferUsages::STORAGE);

    let texture = |label, side: u32, layers: u32, levels, format| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: layers },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    };
    let layers = library.layers();
    let mut stacks = Vec::new();
    for (stack, side) in SIDES.into_iter().enumerate() {
        let (format, kind) = if stack < 2 {
            (wgpu::TextureFormat::Bc7RgbaUnormSrgb, Format::Colour)
        } else {
            (wgpu::TextureFormat::Bc7RgbaUnorm, Format::Numbers)
        };
        let whole = texture("pictures of the club", side, layers[stack].max(1) as u32, side.ilog2() + 1, format);
        for layer in 0..layers[stack] {
            crate::surfaces::upload(gpu, &whole, layer as u32, kind, &library.layer(stack, layer)?)?;
            if layer % 8 == 7 {
                settle()?;
            }
        }
        settle()?;
        stacks.push(whole.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        }));
    }
    let fill = |texture: &wgpu::Texture, bytes: &[u8]| {
        let size = texture.size();
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * size.width), rows_per_image: Some(size.height) };
        gpu.queue.write_texture(texture.as_image_copy(), bytes, layout, size);
    };
    let light = library.light()?;
    let formats = [wgpu::TextureFormat::Rgb9e5Ufloat, wgpu::TextureFormat::Rgba8Unorm];
    let maps = formats.map(|format| texture("light in the club", light.size[0], 1, 1, format));
    fill(&maps[0], bytemuck::cast_slice(&light.lamps));
    fill(&maps[1], bytemuck::cast_slice(&light.others));
    let around = library.air()?;
    fill(&air[0], bytemuck::cast_slice(&around.lamps));
    fill(&air[1], bytemuck::cast_slice(&around.others));
    // The pictures of all rooms, level after level.
    let size = wgpu::Extent3d { width: VIEW[0], height: VIEW[1], depth_or_array_layers: ROOMS as u32 };
    let views = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rooms of the club"),
        size,
        mip_level_count: VIEW[2],
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let pictures = library.views()?;
    let mut rest = &pictures[..];
    for level in 0..VIEW[2] {
        let (width, height) = (VIEW[0] >> level, VIEW[1] >> level);
        let (now, later) = rest.split_at((4 * width * height) as usize * ROOMS);
        rest = later;
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level: level, ..views.as_image_copy() },
            now,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * width), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: ROOMS as u32 },
        );
    }
    let views = views.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    let rooms: [RoomData; ROOMS] = std::array::from_fn(|room| {
        let it = plan().views[room];
        RoomData { low: it.low.extend(0.0), high: it.high.extend(0.0), eye: it.eye.extend(0.0) }
    });
    let rooms = buffer("rooms of the club", bytemuck::cast_slice(&rooms), wgpu::BufferUsages::UNIFORM);
    settle()?;
    let maps = maps.map(|it| it.create_view(&Default::default()));
    use wgpu::BindingResource::{Sampler, TextureView};
    let resources = [
        uniform.as_entire_binding(),
        stuffs.as_entire_binding(),
        bulbs.as_entire_binding(),
        TextureView(&stacks[0]),
        TextureView(&stacks[1]),
        TextureView(&stacks[2]),
        TextureView(&stacks[3]),
        TextureView(&maps[0]),
        TextureView(&maps[1]),
        Sampler(sampler),
        TextureView(&views),
        rooms.as_entire_binding(),
    ];
    let entries: Vec<_> = (resources.into_iter().zip(0..)).map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource }).collect();
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("club"), layout, entries: &entries });
    Ok(Held { corners, indices, groups: body.groups, group, low: body.air.low, step: body.air.step })
}

/// The way of a lamp that shines all around: whatever one compares with it is inside its cone.
const ALL_AROUND: Vec4 = Vec4::new(0.0, 0.0, 0.0, -2.0);

/// The strongest lamps of every room.
fn bulbs() -> Vec<BulbData> {
    let mut all = vec![BulbData::default(); ROOMS * BULBS];
    for room in 0..ROOMS {
        let mut own: Vec<_> = plan().lamps.iter().filter(|it| usize::from(it.room) == room).collect();
        own.sort_by(|a, b| b.power.total_cmp(&a.power));
        for (to, lamp) in all[room * BULBS..].iter_mut().zip(own.into_iter().take(BULBS)) {
            // What a lamp of so many watts throws onto something a metre away.
            let light = lamp.colour * lamp.power / (4.0 * std::f32::consts::PI);
            let way = lamp.way.map_or(ALL_AROUND, |(way, cone)| way.extend(cone));
            *to = BulbData { at: lamp.at.extend(0.05), light: light.extend(0.0), way };
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Camera, frame::view_projection};
    use glam::Vec2;

    fn shown(eye: Vec3, target: Vec3) -> Vec<usize> {
        let view = view_projection(&Camera::looking_at(eye, target), 1.6);
        let seen = seen_from(eye, &view);
        (0..ROOMS).filter(|&it| seen[it].is_some()).collect()
    }

    #[test]
    fn doors_show_the_rooms_behind_them() {
        // From the street one sees the garden, but not the cinema at the back.
        let from_street = shown(vec3(0.0, 1.6, -6.0), vec3(0.0, 1.6, 10.0));
        assert!(from_street.contains(&1) && !from_street.contains(&7), "{from_street:?}");
        // In the mirror room everything outside is hidden.
        let mirrors = shown(vec3(10.0, 1.6, 41.5), vec3(10.0, 1.6, 45.0));
        assert_eq!(mirrors, [6]);
        // From the dance floor towards the stage one sees nothing else, and towards the bar
        // its arch.
        assert_eq!(shown(vec3(-3.0, 1.7, 36.0), vec3(-3.0, 1.7, 42.0)), [5]);
        assert!(shown(vec3(-8.0, 1.7, 34.0), vec3(-8.0, 1.7, 26.0)).contains(&2));
    }

    const ACROSS: i32 = 40;
    const DOWN: i32 = 25;

    /// The middle of a point of that picture, from -1 to 1.
    fn place(at: i32, count: i32) -> f32 {
        2.0 * (at as f32 + 0.5) / count as f32 - 1.0
    }

    /// What is closest in each point of a coarse picture: one over how far it is ahead,
    /// among all large things that are not clear, and among those that are drawn. Things
    /// have no back, as on the GPU.
    fn closest(corners: &[Corner], indices: &[u32], groups: &[Group], view: &Mat4, drawn: impl Fn(&Group) -> bool) -> Vec<[(f32, usize); 2]> {
        let mut picture = vec![[(0.0, usize::MAX); 2]; (ACROSS * DOWN) as usize];
        let volume = Volume::new(*view);
        for (number, group) in groups.iter().enumerate() {
            // What is smaller hides nothing.
            if group.step != Step::Solid || group.size > 1 || !volume.touches(group.low, group.high) {
                continue;
            }
            let drawn = drawn(group);
            let range = group.first as usize..(group.first + group.count) as usize;
            for triangle in indices[range].chunks_exact(3) {
                let clip = [0, 1, 2].map(|it| *view * Vec3::from(corners[triangle[it] as usize].position).extend(1.0));
                let [a, b, c] = clip.map(|it| vec3(it.x, it.y, it.w));
                let turns = a.dot(b.cross(c));
                if turns <= 1e-9 {
                    continue;
                }
                // How much of each corner a point has, divided by how far it is ahead:
                // this also holds for triangles that reach behind the camera.
                let parts = [b.cross(c), c.cross(a), a.cross(b)].map(|it| it / turns);
                let (mut low, mut high) = (Vec2::NEG_ONE, Vec2::ONE);
                if clip.iter().all(|it| it.w > 0.01) {
                    let flat = [a, b, c].map(|it| vec2(it.x, it.y) / it.z);
                    low = low.max(flat[0].min(flat[1]).min(flat[2]));
                    high = high.min(flat[0].max(flat[1]).max(flat[2]));
                }
                let span = |low: f32, high: f32, count: i32| {
                    let at = |it: f32| (it + 1.0) * 0.5 * count as f32 - 0.5;
                    (at(low).ceil() as i32).max(0)..(at(high).floor() as i32 + 1).min(count)
                };
                for y in span(low.y, high.y, DOWN) {
                    for x in span(low.x, high.x, ACROSS) {
                        let point = vec3(place(x, ACROSS), place(y, DOWN), 1.0);
                        let shares = parts.map(|it| it.dot(point));
                        let near: f32 = shares.iter().sum();
                        // Closer than the near plane there is nothing.
                        if shares.iter().all(|&it| it >= 0.0) && near < 1.0 / crate::frame::NEAR {
                            for best in &mut picture[(y * ACROSS + x) as usize][..1 + usize::from(drawn)] {
                                if near > best.0 {
                                    *best = (near, number);
                                }
                            }
                        }
                    }
                }
            }
        }
        picture
    }

    /// From where the guests are, to all sides. Without a library there is nothing to see.
    #[test]
    fn nobody_looks_through_a_wall() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/library").join(studio_assets::club::FILE);
        let Ok(mut library) = Library::open(&file) else { return };
        let body = library.body().expect("the library is whole");
        let stand = Stand { origin: Vec3::ZERO, right: Vec3::X, into: Vec3::NEG_Z };
        let every = std::env::var("CLUB_EVERY").ok().and_then(|it| it.parse().ok()).unwrap_or(6);
        let places: Vec<_> = plan().places.iter().enumerate().step_by(every).collect();
        let look = |&(number, place): &(usize, &studio_town::club::Place)| {
            let mut holes = Vec::new();
            for turn in 0..5 {
                let (sin, cos) = (number as f32 * 0.7 + std::f32::consts::TAU * turn as f32 / 5.0).sin_cos();
                let own = place.at + Vec3::Y * 1.75;
                let eye = stand.matrix().transform_point3(own);
                let view = view_projection(&Camera::looking_at(eye, eye + vec3(sin, -0.15, cos)), 1.6) * stand.matrix();
                let (rooms, volume) = (seen_from(own, &view), Volume::new(view));
                let picture = closest(&body.corners, &body.indices, &body.groups, &view, |it| shows(it, &view, &volume, &rooms));
                let missing: Vec<usize> = (0..picture.len()).filter(|&it| picture[it][0].0 > picture[it][1].0 * 1.0001).collect();
                if let Some(&first) = missing.get(missing.len() / 2) {
                    let (near, group) = picture[first][0];
                    let (x, y) = (first as i32 % ACROSS, first as i32 / ACROSS);
                    let clip = Vec4::new(self::place(x, ACROSS), self::place(y, DOWN), crate::frame::NEAR * near, 1.0) / near;
                    let hit = (view.inverse() * clip).truncate();
                    let of = body.groups[group].room;
                    holes.push(format!("{} points from {own:.2} in room {} to {hit:.2} in room {of}", missing.len(), place.room));
                }
            }
            holes
        };
        let holes: Vec<String> = std::thread::scope(|scope| {
            let jobs: Vec<_> = places.chunks(places.len().div_ceil(4)).map(|part| scope.spawn(move || part.iter().flat_map(look).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|it| it.join().expect("it looks around")).collect()
        });
        assert!(holes.is_empty(), "{} views have holes:\n{}", holes.len(), holes.join("\n"));
    }
}
