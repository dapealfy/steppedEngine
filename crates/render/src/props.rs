//! Props: boats, benches, crates and whatever else came out of Tripo. Every version of every
//! model lies on the GPU once. For each copy a frame picks the version that its distance asks
//! for, and all copies that show the same one are drawn in one go. See props.wgsl, and props.rs
//! in studio-town.

use std::f32::consts::TAU;
use std::ops::Range;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4, vec3};
use studio_assets::Format;
use studio_assets::props::{Corner, LEVELS, Model, Props as Library, SIDE, Version};
use studio_core::Gpu;
use studio_town::{Dye, Placed, Prop};
use wgpu::util::DeviceExt;

use crate::actors::Mover;
use crate::cars::{array_view, around};
use crate::frame::{CASCADES, Cascade, Volume};
use crate::lamps::{SHADES, Shade};
use crate::plants::{Targets, sunward};

/// A simpler version may be off by so much of a pixel, and in a map of shadows by so much of a
/// texel.
const UNSEEN: f32 = 0.7;
/// A pixel of its own picture may be so many times as large as one on the screen.
const BLUR: f32 = 1.2;
/// What is smaller in the picture than so many pixels is left out.
const TINY: f32 = 1.5;
/// Further away than this nobody sees a boat rock, in metres.
const CALM: f32 = 160.0;
/// Animals whose heads turn, in the order in which props.wgsl knows their necks, and up to how far away.
const LOOK_AROUND: [Prop; 2] = [Prop::MonkeySits, Prop::MonkeyWalks];
const NOTICED: f32 = 45.0;
/// The lists of copies: one for the picture, one for each cascade, one for the lids of boats,
/// and two for each lamp that throws shadows.
const LISTS: usize = CASCADES + 2 + 2 * SHADES;
const PICTURE: usize = 0;
const LIDS: usize = CASCADES + 1;
const LAMPS: usize = CASCADES + 2;
/// Those that move come after those that stand, for each lamp.
const MOVING: usize = LAMPS + SHADES;

/// A copy to draw. Matches `PropThing` in props.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Thing {
    rows: [Vec4; 3],
    look: [f32; 4],
}

/// Copies that show the same version of the same model.
struct Draw {
    indices: Range<u32>,
    base: i32,
    things: Range<u32>,
}

pub struct Props {
    layout: wgpu::BindGroupLayout,
    scene: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    lid: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    group: Option<wgpu::BindGroup>,
    corners: Option<wgpu::Buffer>,
    indices: Option<wgpu::Buffer>,
    /// For each [`Prop`], if the library has it.
    models: Vec<Option<Model>>,
    /// What this frame draws, list by list, and the copies of all of it.
    draws: [Vec<Draw>; LISTS],
    things: Option<wgpu::Buffer>,
    /// Those that move on their own, or that only the game knows about.
    carried: Vec<Placed>,
    movers: Vec<Mover>,
    /// When the frame before was, for whatever rocks on the water.
    before: f32,
}

impl Props {
    /// The layouts are those of the frame, the maps of the terrain, the light, and what stands in
    /// its place in shadow passes.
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
        let (scene, shadow) = (groups("props", light), groups("shadows of props", nothing));
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/noise.wgsl",
            "shaders/gloss.wgsl",
            "shaders/rooms.wgsl",
            "shaders/props.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("props"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Corner>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4, 2 => Unorm16x2, 3 => Uint32],
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Thing>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4],
            }),
        ];
        let pipeline = |label, layout, vertex, fragment: Option<(&str, wgpu::ColorTargetState)>, compare, bias, samples| {
            let colours = fragment.map(|(entry, target)| (entry, [Some(target)]));
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                // Sheets and cloth have only one side in many models.
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: targets.depth,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias,
                }),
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
        use wgpu::CompareFunction::{Greater, Less};
        let shadow_bias = wgpu::DepthBiasState { constant: 1, slope_scale: 1.5, clamp: 0.0 };
        let hidden = wgpu::ColorTargetState { write_mask: wgpu::ColorWrites::empty(), ..targets.light.into() };
        Self {
            scene: pipeline(
                "props",
                &scene,
                "place_prop",
                Some(("shade_prop", targets.light.into())),
                Greater,
                Default::default(),
                targets.samples,
            ),
            shadow: pipeline("shadows of props", &shadow, "place_prop_shadow", None, Less, shadow_bias, 1),
            // It only takes the place of the sea, and leaves the picture alone.
            lid: pipeline("lids of props", &scene, "place_prop", Some(("shade_prop_lid", hidden)), Greater, Default::default(), 1),
            layout,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("props"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            }),
            group: None,
            corners: None,
            indices: None,
            models: vec![None; Prop::ALL.len()],
            draws: Default::default(),
            things: None,
            carried: Vec::new(),
            movers: Vec::new(),
            before: 0.0,
        }
    }

    /// Takes everything in from the library.
    pub fn load(&mut self, gpu: &Gpu, path: &Path) -> Result<(), String> {
        if !gpu.device.features().contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
            return Err("this GPU can't read compressed textures".into());
        }
        let mut library = Library::open(path)?;
        let texture = |label, format| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: library.pages() as u32 },
                mip_level_count: LEVELS as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let maps = [
            (texture("props, colours", wgpu::TextureFormat::Bc7RgbaUnormSrgb), Format::Colour),
            (texture("props, normals", wgpu::TextureFormat::Bc7RgbaUnorm), Format::Numbers),
        ];
        for page in 0..library.pages() {
            for ((texture, format), blocks) in maps.iter().zip(library.page(page)?) {
                crate::surfaces::upload(gpu, texture, page as u32, *format, &blocks)?;
            }
            // Lets go of the copies, so that not all of them pile up in memory.
            gpu.queue.submit([]);
            gpu.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|error| error.to_string())?;
        }
        let [colours, normals] = maps.map(|it| array_view(&it.0));
        self.group = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("props"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&colours) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&normals) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        }));
        let [corners, indices] = library.triangles()?;
        let buffer = |label, contents: &[u8], usage| {
            Some(gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage }))
        };
        self.corners = buffer("corners of props", &corners, wgpu::BufferUsages::VERTEX);
        self.indices = buffer("triangles of props", &indices, wgpu::BufferUsages::INDEX);
        let model = |prop: &Prop| library.models().iter().find(|it| it.name == prop.name()).cloned();
        self.models = Prop::ALL.iter().map(model).collect();
        Ok(())
    }

    /// Replaces those that move on their own.
    pub fn set(&mut self, carried: &[Placed]) {
        self.carried.clear();
        self.carried.extend_from_slice(carried);
    }

    pub fn clear(&mut self) {
        self.carried.clear();
    }

    /// Picks what to draw: of all that `stand` in the towns, and of those that move. A metre that
    /// is a metre away is `pixels` large.
    pub fn follow<'a>(
        &mut self,
        gpu: &Gpu,
        stand: impl Iterator<Item = &'a Placed>,
        (eye, pixels): (Vec3, f32),
        seen: &Volume,
        (cascades, casts, lamps): (&[Cascade; CASCADES], [bool; CASCADES], &[Shade]),
        time: f32,
    ) {
        self.movers.clear();
        self.draws.iter_mut().for_each(Vec::clear);
        let before = std::mem::replace(&mut self.before, time);
        let shades: Vec<_> = cascades.iter().map(|it| (Volume::new(it.matrix), sunward(it), it.texel)).collect();
        let mut lists: [Vec<(u32, Thing)>; LISTS] = Default::default();
        let all = stand.map(|it| (*it, false)).chain(self.carried.iter().map(|it| (*it, true)));
        for (it, mut moving) in all {
            let Some(model) = &self.models[it.prop as usize] else { continue };
            let (mut now, mut then) = (it.now, it.before);
            let (low, high) = around(&now, model.low, model.high);
            let away = eye.distance(eye.clamp(low, high)).max(0.3);
            if (high - low).max_element() * pixels / away < TINY {
                continue;
            }
            let luck = luck(now.w_axis.truncate());
            // Boats that were pulled up onto a beach lie still.
            if it.prop.shape().floats && away < CALM && now.w_axis.y < 0.4 {
                let size = model.high - model.low;
                (now, then) = (now * rocking(size, time, luck), then * rocking(size, before, luck));
                moving = true;
            }
            let scale = now.x_axis.length();
            // Shadows have no pictures that could be too coarse.
            let version = |pixel: f32, blur: f32| {
                let fine = |it: &Version| it.off * scale < UNSEEN * pixel && it.texel * scale < blur * pixel;
                model.versions.iter().rposition(fine).unwrap_or(0) as u32
            };
            // A colour as a whole number that an `f32` holds exactly, and a turn as a negative one.
            let dye = match it.dye {
                None => 0.0,
                Some(Dye::Colour([r, g, b])) => 1.0 + u32::from_le_bytes([r, g, b, 0]) as f32,
                Some(Dye::Turned(share)) => -share,
            };
            let head = LOOK_AROUND.iter().position(|prop| *prop == it.prop).filter(|_| away < NOTICED);
            let head = head.map_or(0.0, |kind| 8.0 * (kind + 1) as f32 + looking(time, luck));
            moving |= head != 0.0;
            let thing = |cascade: usize| Thing { rows: [0, 1, 2].map(|row| now.row(row)), look: [it.open, luck, cascade as f32 + head, dye] };
            let key = |version: u32| (it.prop as u32) << 3 | version;
            if seen.touches(low, high) {
                lists[PICTURE].push((key(version(away / pixels, BLUR)), thing(0)));
                if model.lid.is_some() {
                    lists[LIDS].push((key(0), thing(0)));
                }
                if now != then {
                    self.movers.push(Mover { now, before: then, low: model.low, high: model.high });
                }
            }
            // Hardly any sun gets to what stands in a room with lamps.
            if it.open < 0.0 {
                continue;
            }
            // What is smaller than a texel would throw a shadow as wide as that, or none, by chance.
            let size = (high - low).max_element();
            for (cascade, (volume, side, texel)) in shades.iter().enumerate().filter(|(index, it)| casts[*index] && size > 0.7 * it.2) {
                // What stands further towards the sun throws its shadow somewhere else.
                let furthest = Vec3::select(side.truncate().cmpgt(Vec3::ZERO), high, low);
                if side.dot(furthest.extend(1.0)) >= 0.0 && volume.touches(low, high) {
                    lists[1 + cascade].push((key(version(*texel, f32::INFINITY)), thing(cascade)));
                }
            }
            for (lamp, shade) in lamps.iter().enumerate().filter(|(_, it)| it.touches(low, high)) {
                let list = if moving { MOVING } else { LAMPS } + lamp;
                lists[list].push((key(version(shade.cascade.texel, f32::INFINITY)), thing(0)));
            }
        }
        let mut things = Vec::new();
        for (index, list) in lists.iter_mut().enumerate() {
            list.sort_by_key(|it| it.0);
            for same in list.chunk_by(|a, b| a.0 == b.0) {
                let model = self.models[same[0].0 as usize >> 3].as_ref().expect("it was found before");
                let version = if index == LIDS { model.lid.as_ref() } else { model.versions.get(same[0].0 as usize & 7) };
                let first = things.len() as u32;
                things.extend(same.iter().map(|it| it.1));
                self.draws[index].extend(version.map(|it| Draw {
                    indices: it.indices.clone(),
                    base: it.base,
                    things: first..things.len() as u32,
                }));
            }
        }
        self.hand_over(gpu, &things);
    }

    fn hand_over(&mut self, gpu: &Gpu, things: &[Thing]) {
        let bytes: &[u8] = bytemuck::cast_slice(things);
        if self.things.as_ref().is_none_or(|it| it.size() < bytes.len() as u64) {
            self.things = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("places of props"),
                size: (bytes.len() as u64).next_power_of_two().max(1 << 14),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = self.things.as_ref().filter(|_| !bytes.is_empty()) {
            gpu.queue.write_buffer(buffer, 0, bytes);
        }
    }

    /// Draws them into the picture, or into the map of a cascade, with the other groups of the
    /// pass bound. It puts its own group in the place of the plants', and returns whether it did.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, cascade: Option<usize>) -> bool {
        let pipeline = if cascade.is_some() { &self.shadow } else { &self.scene };
        self.draw_list(pass, pipeline, cascade.map_or(PICTURE, |it| 1 + it))
    }

    /// Draws those in the light of a lamp into the map of its shadows, with its view bound in
    /// place of the sun's: those that stand where they were put, or those that are `moving`.
    pub fn draw_lamp_shadow(&self, pass: &mut wgpu::RenderPass<'_>, lamp: usize, moving: bool) -> bool {
        self.draw_list(pass, &self.shadow, if moving { MOVING } else { LAMPS } + lamp)
    }

    /// Closes every open boat, in the pass of the water and before that. Returns whether its
    /// group took the place of the water's.
    pub fn draw_lids(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        self.draw_list(pass, &self.lid, LIDS)
    }

    fn draw_list(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline, list: usize) -> bool {
        let (Some(group), Some(corners), Some(indices), Some(things)) = (&self.group, &self.corners, &self.indices, &self.things)
        else {
            return false;
        };
        if self.draws[list].is_empty() {
            return false;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(3, group, &[]);
        pass.set_vertex_buffer(0, corners.slice(..));
        pass.set_vertex_buffer(1, things.slice(..));
        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
        for it in &self.draws[list] {
            pass.draw_indexed(it.indices.clone(), it.base, it.things.clone());
        }
        true
    }

    pub fn movers(&self) -> &[Mover] {
        &self.movers
    }
}

/// A number from 0 to 1 that belongs to a place.
fn luck(place: Vec3) -> f32 {
    (place.dot(vec3(12.9898, 4.1414, 78.233)).sin() * 43758.547).rem_euclid(1.0)
}

/// How the water has moved a boat at a time that lies in a harbour: a little up or down, over to
/// one side, and by the bow. A long one is slower, and moves less.
fn rocking(size: Vec3, time: f32, luck: f32) -> Mat4 {
    let calm = (size.z / 7.0).max(0.5);
    let wave = |seconds: f32, start: f32| ((time / (seconds * calm.sqrt()) + start * luck) * TAU).sin();
    let rise = 0.035 * (wave(3.7, 7.0) + 0.5 * wave(2.3, 13.0)) / calm.sqrt();
    let roll = 0.030 * (wave(3.1, 17.0) + 0.6 * wave(4.9, 5.0)) / calm;
    let pitch = 0.010 * (wave(4.1, 11.0) + 0.6 * wave(2.9, 3.0)) / calm;
    Mat4::from_rotation_translation(Quat::from_rotation_z(roll) * Quat::from_rotation_x(pitch), Vec3::Y * rise)
}

/// Where an animal looks at a time, in half circles: for a few seconds it watches something, then its head goes on to the next
/// at once.
fn looking(time: f32, luck: f32) -> f32 {
    let beat = time / (1.6 + 2.2 * luck) + 50.0 * luck;
    let way = |count: f32| {
        let it = ((count * 12.9898 + luck * 78.233).sin() * 43758.547).rem_euclid(1.0) * 2.0 - 1.0;
        // Mostly ahead.
        0.36 * it * it.abs().sqrt()
    };
    let gone = (beat.fract() / 0.13).min(1.0);
    let share = gone * gone * (3.0 - 2.0 * gone);
    way(beat.floor() - 1.0) * (1.0 - share) + way(beat.floor()) * share
}

fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("props"),
        entries: &[
            entry(0, texture),
            entry(1, texture),
            entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_monkey_looks_around_without_breaking_its_neck() {
        for luck in [0.0, 0.31, 0.77, 1.0] {
            let looks: Vec<f32> = (0..9000).map(|step| looking(step as f32 / 60.0, luck)).collect();
            assert!(looks.iter().all(|it| it.abs() < 0.37), "further than its neck allows");
            assert!(looks.windows(2).all(|it| (it[1] - it[0]).abs() < 0.09), "its head jumps");
            let still = looks.windows(2).filter(|it| it[0] == it[1]).count();
            assert!(still > 7000, "it only rests for {still} frames");
        }
    }

    #[test]
    fn a_moored_boat_stays_where_it_is_and_never_leans_far() {
        for (size, most) in [(vec3(3.8, 2.4, 7.0), 0.06), (vec3(5.3, 7.3, 24.0), 0.02)] {
            for step in 0..4000 {
                let moved = rocking(size, step as f32 * 0.1, 0.37);
                let up = moved.transform_vector3(Vec3::Y);
                assert!(up.angle_between(Vec3::Y) < most, "it leans {} radians", up.angle_between(Vec3::Y));
                assert!(moved.w_axis.truncate().length() < 0.06);
                // Nor does it jump from one frame to the next.
                let next = rocking(size, step as f32 * 0.1 + 0.033, 0.37);
                let side = vec3(0.5 * size.x, 0.0, 0.5 * size.z);
                assert!(moved.transform_point3(side).distance(next.transform_point3(side)) < 0.012);
            }
        }
    }
}
