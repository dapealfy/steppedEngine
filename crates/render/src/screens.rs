//! The LED screens on the streets. Their adverts play one after the other, all around the clock.
//! A thread of its own reads and unpacks each picture shortly before it is shown. Every lamp of
//! a screen is drawn by itself as long as one can tell them apart, and at night the picture sheds
//! its colours on the street. See screens.wgsl, lamps.rs, and videotron.rs of studio-town.

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, vec3};
use studio_assets::screens::{Adverts, LAMPS, PARTS, Picture, RATE};
use studio_core::Gpu;
use studio_town::{SCREEN, Screen};

use crate::frame::Volume;
use crate::lamps::Wall as Shining;
use crate::plants::Targets;

/// So many of them show something else at the same time. Matches the layers of the texture.
const CHANNELS: usize = 3;
/// As many screens as screens.wgsl has room for.
const MOST: usize = 32;
/// Further away than this nobody makes out a screen, in metres.
const LAST: f32 = 3500.0;
/// Closer than this one sees what it sheds on the street, even with the back to it.
const LIGHTS: f32 = 260.0;
/// How bright one third of a screen is that shows nothing but white, as [`studio_core::Lamp`] counts it.
const BRIGHT: f32 = 18.0;
/// How much more colour than its picture the light of a screen has.
const PURE: f32 = 1.8;

/// Matches `Wall` in screens.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Wall {
    middle: Vec3,
    channel: u32,
    right: Vec3,
    luck: f32,
    up: Vec3,
    _pad: f32,
}

/// Reads the pictures.
struct Player {
    /// Which channel wants which picture.
    wants: Sender<(usize, usize)>,
    ready: Receiver<(usize, usize, Picture)>,
    /// Where in the row of all pictures each channel begins, and how many there are.
    starts: [usize; CHANNELS],
    total: usize,
    /// What each channel has asked for last.
    asked: [Option<usize>; CHANNELS],
}

impl Player {
    fn new(mut adverts: Adverts) -> Self {
        let list = adverts.list();
        // All of them show the same row of adverts, and never the same one at the same time.
        let starts = std::array::from_fn(|channel| list[channel * list.len() / CHANNELS].first);
        let total = list.iter().map(|it| it.count).sum();
        let (wants, wanted) = channel::<(usize, usize)>();
        let (gives, ready) = channel();
        let read = move || {
            while let Ok(first) = wanted.recv() {
                // Whatever somebody asked for before that is late by now.
                let mut latest = [None; CHANNELS];
                for (channel, number) in std::iter::once(first).chain(wanted.try_iter()) {
                    latest[channel] = Some(number);
                }
                for (channel, number) in latest.into_iter().enumerate().filter_map(|(channel, it)| Some((channel, it?))) {
                    match adverts.picture(number) {
                        Ok(picture) => {
                            if gives.send((channel, number, picture)).is_err() {
                                return;
                            }
                        }
                        Err(problem) => return eprintln!("The screens in the streets stop: {problem}"),
                    }
                }
            }
        };
        if let Err(problem) = std::thread::Builder::new().name("screens".into()).spawn(read) {
            eprintln!("The screens in the streets stay dark: {problem}");
        }
        Self { wants, ready, starts, total, asked: [None; CHANNELS] }
    }

    /// The picture that a channel shows at a time.
    fn number(&self, channel: usize, time: f32) -> usize {
        ((time.max(0.0) * RATE) as usize + self.starts[channel]) % self.total
    }
}

pub struct Screens {
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    walls: wgpu::Buffer,
    pictures: wgpu::Texture,
    player: Option<Player>,
    /// The mean colours of what each channel shows, from left to right, once it shows something.
    sheds: [Option<[[f32; 3]; PARTS]>; CHANNELS],
    /// The channel of each screen in the scene, and the screens that this was worked out for.
    channels: Vec<usize>,
    known: Vec<Screen>,
    drawn: u32,
    /// Those whose light falls on what the camera sees.
    pub shining: Vec<Shining>,
}

impl Screens {
    /// The layouts are those of the frame, the terrain and the light.
    pub fn new(gpu: &Gpu, [frame, terrain, light]: [&wgpu::BindGroupLayout; 3], targets: &Targets<'_>) -> Self {
        let device = &gpu.device;
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screens"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                }),
                entry(1, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2Array,
                    multisampled: false,
                }),
                entry(2, wgpu::ShaderStages::FRAGMENT, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let source = wgsl!(
            "shaders/frame.wgsl",
            "shaders/marks.wgsl",
            "shaders/atmosphere.wgsl",
            "shaders/clouds.wgsl",
            "shaders/light.wgsl",
            "shaders/screens.wgsl",
        );
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("screens"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let groups = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("screens"),
            bind_group_layouts: &[Some(frame), Some(terrain), Some(light), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("screens"),
            layout: Some(&groups),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("stand_screen"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: targets.depth,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: targets.samples, ..Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("shade_screen"),
                compilation_options: Default::default(),
                targets: &[Some(targets.light.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let walls = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screens"),
            size: (MOST * size_of::<Wall>()) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pictures = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("what the screens show"),
            size: wgpu::Extent3d { width: LAMPS[0], height: LAMPS[1], depth_or_array_layers: CHANNELS as u32 },
            mip_level_count: LAMPS[0].ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("screens"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        let view = pictures.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let resources = [walls.as_entire_binding(), wgpu::BindingResource::TextureView(&view), wgpu::BindingResource::Sampler(&sampler)];
        let entries: Vec<_> = (0..).zip(resources).map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }).collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("screens"), layout: &layout, entries: &entries });
        Self {
            pipeline,
            group,
            walls,
            pictures,
            player: None,
            sheds: [None; CHANNELS],
            channels: Vec::new(),
            known: Vec::new(),
            drawn: 0,
            shining: Vec::new(),
        }
    }

    pub fn load(&mut self, path: &Path) -> Result<(), String> {
        self.player = Some(Player::new(Adverts::open(path)?));
        self.sheds = [None; CHANNELS];
        Ok(())
    }

    /// Finds out which screens there are to see for somebody at `eye`, and gets their pictures. `evening`
    /// is how much of the light of lamps one sees. With `now` it waits for the pictures.
    pub fn follow(&mut self, gpu: &Gpu, screens: &[Screen], (eye, visible): (Vec3, &Volume), evening: f32, time: f32, now: bool) {
        (self.drawn, self.shining) = (0, Vec::new());
        let Some(player) = &mut self.player else { return };
        if self.known != screens {
            (self.channels, self.known) = (channels(screens), screens.to_vec());
        }
        let half = 0.5 * SCREEN;
        let mut close: Vec<(f32, usize, bool)> = Vec::new();
        for (index, screen) in screens.iter().enumerate() {
            let middle = screen.middle();
            let away = middle.distance(eye);
            let around = vec3(half.x, half.y, half.x);
            let seen = away < LAST && (eye - middle).dot(screen.out()) > 0.0 && visible.touches(middle - around, middle + around);
            if seen || evening > 0.0 && away < LIGHTS {
                close.push((away, index, seen));
            }
        }
        close.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        close.truncate(MOST);
        let mut waits = [false; CHANNELS];
        for channel in close.iter().map(|it| self.channels[it.1]) {
            let number = player.number(channel, time);
            if player.asked[channel] != Some(number) && player.wants.send((channel, number)).is_ok() {
                (player.asked[channel], waits[channel]) = (Some(number), true);
            }
        }
        while let Some((channel, number, picture)) = if now && waits.contains(&true) {
            player.ready.recv_timeout(Duration::from_secs(5)).ok()
        } else {
            player.ready.try_recv().ok()
        } {
            waits[channel] &= player.asked[channel] != Some(number);
            self.sheds[channel] = Some(picture.sheds);
            upload(gpu, &self.pictures, channel, &picture.levels);
        }
        let mut walls = Vec::new();
        for (_, index, seen) in close {
            let (screen, channel) = (&screens[index], self.channels[index]);
            let Some(sheds) = self.sheds[channel] else { continue };
            let (middle, right) = (screen.middle(), screen.right());
            if seen {
                let luck = (index as f32 * 0.618).fract();
                walls.push(Wall { middle, channel: channel as u32, right: right * half.x, luck, up: Vec3::Y * half.y, _pad: 0.0 });
            }
            if evening > 0.0 && middle.distance(eye) < LIGHTS {
                let colours = sheds.map(|it| {
                    // Their three colours are purer than those of a picture.
                    let grey = Vec3::from(it).dot(vec3(0.2126, 0.7152, 0.0722));
                    (grey + (Vec3::from(it) - grey) * PURE).max(Vec3::ZERO) * BRIGHT * evening
                });
                self.shining.push(Shining { middle, out: screen.out(), aside: right * SCREEN.x / PARTS as f32, colours, power: 0.25 * BRIGHT * evening });
            }
        }
        self.drawn = walls.len() as u32;
        if self.drawn > 0 {
            gpu.queue.write_buffer(&self.walls, 0, bytemuck::cast_slice(&walls));
        }
    }

    /// Draws them, and returns whether that has changed the last of the groups.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        if self.drawn == 0 {
            return false;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(3, &self.group, &[]);
        pass.draw(0..6, 0..self.drawn);
        true
    }
}

/// Which channel each screen shows: the one that is shown furthest away from it.
fn channels(screens: &[Screen]) -> Vec<usize> {
    let mut found: Vec<usize> = Vec::new();
    for screen in screens {
        let nearest = |channel: usize| {
            let others = screens.iter().zip(&found).filter(|it| *it.1 == channel);
            others.map(|it| it.0.foot.distance(screen.foot)).fold(f32::MAX, f32::min)
        };
        let best = (0..CHANNELS).rev().max_by(|&a, &b| nearest(a).total_cmp(&nearest(b)));
        found.push(best.unwrap_or(0));
    }
    found
}

fn upload(gpu: &Gpu, pictures: &wgpu::Texture, channel: usize, levels: &[Vec<[u8; 4]>]) {
    for (level, pixels) in (0..pictures.mip_level_count()).zip(levels) {
        let [width, height] = LAMPS.map(|it| (it >> level).max(1));
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: pictures,
                mip_level: level,
                origin: wgpu::Origin3d { x: 0, y: 0, z: channel as u32 },
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(pixels),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * width), rows_per_image: None },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;
    use studio_town::Stand;

    #[test]
    fn neighbours_show_different_adverts() {
        let at = |x: f32| Screen { foot: vec3(x, 0.0, 0.0), ahead: vec2(0.0, 1.0), stand: Stand::Post };
        let found = channels(&[at(0.0), at(300.0), at(600.0), at(900.0)]);
        assert!(found.windows(2).all(|it| it[0] != it[1]), "{found:?}");
    }
}
