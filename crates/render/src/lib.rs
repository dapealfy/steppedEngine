//! Draws a scene with wgpu. Knows nothing about windows or the interface.

/// Joins shader files into one source. With `FRESH_SHADERS` set they are read
/// anew at every start, so that a change needs no building.
macro_rules! wgsl {
    ($($file:literal),* $(,)?) => {
        $crate::joined(&[$((concat!(env!("CARGO_MANIFEST_DIR"), "/src/", $file), include_str!($file))),*])
    };
}

mod actors;
mod below;
mod blaze;
mod caustics;
mod camera;
mod cars;
mod club;
mod crowd;
mod cut;
mod dome;
mod fans;
mod felled;
mod frame;
mod frost;
mod glasses;
mod glow;
mod ground;
mod hand;
mod heavens;
mod kinds;
mod lamps;
mod land;
mod lens;
mod marks;
mod materials;
mod mirrors;
mod nearest;
mod people;

pub use hand::Grip;
pub use materials::Splat;
mod plants;
mod props;
mod rain;
mod ripples;
mod roads;
mod screens;
mod sky;
mod splash;
mod structures;
mod surfaces;
mod timer;
mod town;
mod wake;
mod water;
mod waves;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::{Mat4, UVec2, Vec2, Vec3, Vec4, vec3, vec4};
use studio_core::{Gpu, Group, HeightField, Id, Network, Pool, Scene, Sun, Terrain, Wind, read_texture, wind};

use actors::{Actors, Moving, bodies, things};
use below::Below;
use blaze::Blazes;
use cars::Cars;
use club::Club;
use crowd::Crowd;
use dome::Dome;
use frame::{CASCADES, FrameUniforms, Map, SHADOW_SIZE, Volume};
use glow::{Glow, Halo};
use ground::{Ground, Selection, texture_entry};
use heavens::Heavens;
use lamps::{Lamps, SHADES};
use lens::{Soft, Softener};
use nearest::Closest;
use people::People;
use plants::{Plants, Targets};
use props::Props;
use rain::Rain;
use roads::Roads;
use screens::Screens;
use sky::Sky;
use structures::Built;
use town::Towns;
use water::Water;

pub use actors::Mover;
pub use blaze::{Blast, Flame, Scorch, Spark};
pub use camera::Camera;
pub use felled::Felled;
pub use studio_core::Lamp;
pub use plants::{BakedPlants, Gathering, Instance, Portrait, turn};
pub use fans::Rib;
pub use ripples::{By, Dip, Stir};
pub use splash::Spray;
pub use waves::swell;
pub use studio_assets::library::Form;
pub use timer::GpuTimer;
pub use town::SKINS;
pub use studio_town::{Detail, Lot, Manner, Service, Settled};

/// Light is added up in linear HDR and turned into display colours at the very end.
/// How wide and high the pictures of [`Renderer::photograph`] are: a whole number of aligned rows.
pub const PHOTOGRAPH: u32 = 384;
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Samples per pixel along edges. Apple's GPUs resolve these on the chip,
/// without keeping them in memory.
const SAMPLES: u32 = 4;
/// Leaves swing up and down, and so much of that down the wind. Matches plants.wgsl.
const SWINGS_ALONG: f32 = 0.35;
/// The tangent of half the angle of a normal lens.
const NORMAL_LENS: f32 = 0.414;

/// How to look at a scene.
#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    pub camera: Camera,
    pub grid: bool,
    /// Play lighting, humid air and screen-space effects.
    pub sky_engine: bool,
    /// Marks the ground where a brush points.
    pub brush: Option<Ring>,
    /// Leaves out the haze over distance, for maps.
    pub clear_air: bool,
    /// Seconds, for whatever moves in the wind.
    pub time: f32,
    /// Draw everything as it is now, even if that takes longer. Pictures need it,
    /// a window would rather keep moving.
    pub settled: bool,
    /// How large the finished picture is shown, which may be larger than it is
    /// drawn. Frames are blended at this size. Zero for the size it is drawn at.
    pub shown: UVec2,
    /// How many pixels high the picture usually is. Trees look as they do at that size, or all of
    /// them would change whenever it is drawn smaller for a while. Zero for the size it is drawn at.
    pub usual: u32,
    /// Blend frames over time. Without it every frame stands on its own.
    pub blended: bool,
}

/// What a camera makes unsharp: everything that is not as far away as what it looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// So many metres away everything is sharp.
    pub focus: f32,
    /// How wide a point of light gets that is infinitely far away, as a part of the
    /// picture's height: 0.01 is hardly more than nothing, 0.03 a portrait.
    pub blur: f32,
}

/// The outline of a brush on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    /// East and south.
    pub at: Vec2,
    pub radius: f32,
    /// Where it begins to fade, counted from the middle.
    pub inner: f32,
}

/// What there is to see.
#[derive(Clone, Copy)]
pub struct World<'a> {
    pub scene: &'a Scene,
    pub terrain: &'a Terrain,
    /// A copy of the terrain's heights, which may be a frame or two old.
    pub heights: &'a HeightField,
    /// The water of the scene's lakes on this ground.
    pub pools: &'a [Pool],
    /// Where its roads run and meet.
    pub roads: &'a Arc<Network>,
    /// Another number whenever the heights have changed.
    pub revision: u64,
}

pub struct Renderer {
    output_format: wgpu::TextureFormat,
    frame: wgpu::Buffer,
    frame_group: wgpu::BindGroup,
    /// The same as seen in a mirror.
    mirror: wgpu::Buffer,
    mirror_group: wgpu::BindGroup,
    light_group: wgpu::BindGroup,
    sky: Sky,
    /// The clouds of Play.
    dome: Dome,
    ground: Ground,
    splat: Splat,
    plants: Plants,
    roads: Roads,
    built: Built,
    towns: Towns,
    /// What there may be on every part of the ground.
    kinds: kinds::Kinds,
    water: Water,
    /// The person in Play, and the cars.
    actors: Actors,
    cars: Cars,
    /// The darkness on the ground below what stands on it.
    below: Below,
    /// Fire and smoke, and what explosions leave behind.
    blazes: Blazes,
    people: People,
    crowd: Crowd,
    props: Props,
    club: Club,
    /// The large screens in the streets, with what they show.
    screens: Screens,
    /// Stands where the light does not belong, in shadow passes.
    nothing: wgpu::BindGroup,
    /// One view of the shadow texture for each cascade.
    shadow_maps: [wgpu::TextureView; CASCADES],
    /// The same for each lamp that throws shadows, and the frame as that lamp sees it: its
    /// view stands where those of the cascades are.
    lamp_maps: [wgpu::TextureView; SHADES],
    /// What stands still in the light of each of those lamps, without what moves.
    lamp_rests: [wgpu::TextureView; SHADES],
    lamp_frames: [(wgpu::Buffer, wgpu::BindGroup); SHADES],
    turns: frame::Turns,
    sky_pipeline: wgpu::RenderPipeline,
    output_pipeline: wgpu::RenderPipeline,
    /// The same through a lens.
    focused_pipeline: wgpu::RenderPipeline,
    rain: Rain,
    softener: Softener,
    smooth: wgpu::Sampler,
    image: Option<Image>,
    history: Option<History>,
    history_pipeline: wgpu::RenderPipeline,
    effects_pipeline: wgpu::RenderPipeline,
    glow: Glow,
    blend: wgpu::Buffer,
    /// Counts frames, for the shake of the camera.
    frame_count: u32,
    weather: Vec4,
    /// How much of the tail above the doors of Merak is lit, if not as the sun says.
    tail: Option<f32>,
    /// How far the door of its kitchen is open.
    kitchen: f32,
    /// In place of the scene's sun, while somebody plays.
    sun: Option<Sun>,
    lens: Option<Lens>,
    /// Where the car is that the camera may go along with.
    company: Option<Vec3>,
    films: bool,
    stops: f32,
    /// How much of what the glass of cars mirrors is taken away.
    filter: f32,
    /// How much of its colours the picture has lost.
    drained: f32,
    cut: cut::Cut,
    /// Only since a card of glass lay on the picture.
    frost: Option<frost::Frost>,
    /// His hand with the phone, if the library has one, and what its light needs.
    hand: Option<hand::Hand>,
    light_layouts: [wgpu::BindGroupLayout; 2],
    /// Those that move, and what moves does not bring with it.
    lamps: Vec<Lamp>,
    /// Those of what moves.
    glowing: Vec<Lamp>,
    shining: Lamps,
}

/// The scene at its own resolution, before it is scaled into place.
struct Image {
    size: UVec2,
    /// Everything solid and the sky, with several samples and without: first the ground still
    /// has no colour.
    edges: wgpu::TextureView,
    bare: wgpu::TextureView,
    solid: wgpu::TextureView,
    /// Of everything solid, with several samples.
    depth: wgpu::TextureView,
    closest: Closest,
    /// The same with all water in front of it.
    light: wgpu::TextureView,
    surface: wgpu::TextureView,
}

/// What the frames before showed, at the size of the window. Two take turns:
/// one is read while the other is written.
struct History {
    size: UVec2,
    frames: [wgpu::TextureView; 2],
    /// Which of them holds the latest frame.
    latest: usize,
    /// How the camera looked then, unshaken.
    seen_from: Option<Mat4>,
    /// How many frames in a row the camera has stood still.
    still: u32,
    /// One for writing each of the two, and one for showing each.
    blends: [wgpu::BindGroup; 2],
    shows: [wgpu::BindGroup; 2],
    /// One for the rain in front of each. Only in Play.
    rains: Option<[wgpu::BindGroup; 2]>,
    /// The image that these groups read.
    of_image: UVec2,
    sky_engine: bool,
    time: f32,
    effects: wgpu::TextureView,
    effects_input: wgpu::BindGroup,
    /// Only in Play.
    halo: Option<Halo>,
    /// Only since there was a lens, with groups for showing each of the two through it.
    soft: Option<(Soft, [wgpu::BindGroup; 2])>,
}

impl Renderer {
    /// `output_format` is what [`Renderer::show`] draws onto. It must not be an
    /// sRGB format, because the shader does that encoding itself.
    pub fn new(gpu: &Gpu, output_format: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let smooth = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let [frame, mirror] = ["frame", "frame in a mirror"].map(|label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size_of::<FrameUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let sky = Sky::new(gpu, &frame, &smooth);
        let dome = Dome::new(gpu, &sky.clouds, &smooth);

        let shadows = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow maps"),
            size: wgpu::Extent3d {
                width: SHADOW_SIZE,
                height: SHADOW_SIZE,
                depth_or_array_layers: CASCADES as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });

        let uniform = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[uniform(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let [frame_group, mirror_group] = [&frame, &mirror].map(|buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frame"),
                layout: &frame_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                }],
            })
        });
        let lamp_frames = std::array::from_fn(|_| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame of a lamp"),
                size: size_of::<FrameUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frame of a lamp"),
                layout: &frame_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
            });
            (buffer, group)
        });
        let lamps = Club::light(gpu);
        let field = lamps::field(gpu);
        let [lamp_shadows, lamp_rests] = lamps::maps(gpu);
        let (light_layout, light_group) = light_group(device, uniform, (&sky, &dome), [&shadows, &lamp_shadows], &smooth, (&lamps, &field));

        let nothing_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nothing"),
            entries: &[],
        });
        let plants_layout = plants::layout(device);
        let ground = Ground::new(
            gpu,
            [
                &frame_layout,
                &light_layout,
                &nothing_layout,
                &plants_layout,
            ],
            LIGHT_FORMAT,
            DEPTH_FORMAT,
            SAMPLES,
        );
        let layout = |label, third| {
            // The same groups for everything in a pass: see `Ground::new`.
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[
                    Some(&frame_layout),
                    Some(&ground.layout),
                    Some(third),
                    Some(&plants_layout),
                ],
                immediate_size: 0,
            })
        };
        let scene_layout = layout("scene", &light_layout);
        let shadow_layout = layout("shadows", &nothing_layout);
        let water = Water::new(
            gpu,
            [&frame_layout, &ground.layout, &light_layout],
            LIGHT_FORMAT,
            DEPTH_FORMAT,
        );
        let sky_pipeline = full_image_pipeline(
            device,
            wgsl!(
                "shaders/frame.wgsl",
                "shaders/atmosphere.wgsl",
                "shaders/clouds.wgsl",
                "shaders/light.wgsl",
                "shaders/sky.wgsl",
            ),
            "draw_sky",
            Some(&scene_layout),
            LIGHT_FORMAT,
            Some(SAMPLES),
        );
        let [output_pipeline, focused_pipeline] = ["develop", "develop_focused"].map(|entry| {
            let source = wgsl!(
                "shaders/frame.wgsl",
                "shaders/motion.wgsl",
                "shaders/spots.wgsl",
                "shaders/tone.wgsl",
                "shaders/output.wgsl",
            );
            full_image_pipeline(device, source, entry, None, output_format, None)
        });
        let effects_pipeline = full_image_pipeline(
            device,
            wgsl!(
                "shaders/frame.wgsl",
                "shaders/marks.wgsl",
                "shaders/noise.wgsl",
                "shaders/sky_engine.wgsl",
            ),
            "sky_effects",
            None,
            LIGHT_FORMAT,
            None,
        );
        let history_pipeline = full_image_pipeline(
            device,
            wgsl!("shaders/marks.wgsl", "shaders/motion.wgsl", "shaders/history.wgsl"),
            "remember",
            None,
            LIGHT_FORMAT,
            None,
        );
        let blend = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blend of frames"),
            size: size_of::<BlendUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let targets = Targets {
            scene: &scene_layout,
            shadow: &shadow_layout,
            late: &water.pipeline_layout,
            light: LIGHT_FORMAT,
            depth: DEPTH_FORMAT,
            samples: SAMPLES,
        };
        let plants = Plants::new(gpu, &frame, plants_layout, &targets);
        let towns = Towns::new(gpu, &targets);
        let cars = Cars::new(gpu, [&frame_layout, &ground.layout, &light_layout, &nothing_layout], &targets);
        let below = Below::new(gpu, [&frame_layout, &ground.layout, &light_layout], LIGHT_FORMAT);
        let rain = Rain::new(gpu, [&frame_layout, &nothing_layout, &light_layout], output_format);
        let blazes = Blazes::new(gpu, [&frame_layout, &ground.layout, &light_layout], &targets);
        let people = People::new(gpu, [&frame_layout, &ground.layout, &light_layout, &nothing_layout], &targets);
        let crowd = Crowd::new(gpu, [&frame_layout, &ground.layout, &light_layout, &nothing_layout], &targets);
        let props = Props::new(gpu, [&frame_layout, &ground.layout, &light_layout, &nothing_layout], &targets);
        let club = Club::new(gpu, [&frame_layout, &ground.layout, &light_layout, &nothing_layout], lamps, &targets);
        let shining = Lamps::new(gpu, field, &targets);
        let screens = Screens::new(gpu, [&frame_layout, &ground.layout, &light_layout], &targets);
        Self {
            output_format,
            nothing: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("nothing"),
                layout: &nothing_layout,
                entries: &[],
            }),
            plants,
            towns,
            roads: Roads::new(gpu),
            built: Built::new(
                gpu,
                [&scene_layout, &shadow_layout],
                LIGHT_FORMAT,
                DEPTH_FORMAT,
                SAMPLES,
            ),
            frame,
            frame_group,
            mirror,
            mirror_group,
            light_group,
            sky,
            dome,
            ground,
            splat: Splat::new(gpu),
            water,
            kinds: kinds::Kinds::default(),
            actors: Actors::default(),
            props,
            cars,
            below,
            blazes,
            people,
            crowd,
            club,
            screens,
            turns: Default::default(),
            shadow_maps: std::array::from_fn(|layer| layer_of(&shadows, layer)),
            lamp_maps: std::array::from_fn(|layer| layer_of(&lamp_shadows, layer)),
            lamp_rests: std::array::from_fn(|layer| layer_of(&lamp_rests, layer)),
            lamp_frames,
            sky_pipeline,
            output_pipeline,
            focused_pipeline,
            rain,
            softener: Softener::new(gpu),
            smooth,
            image: None,
            history: None,
            history_pipeline,
            effects_pipeline,
            glow: Glow::new(gpu),
            blend,
            frame_count: 0,
            weather: Vec4::ZERO,
            tail: std::env::var("PLAY_TAIL").ok().and_then(|it| it.parse().ok()),
            kitchen: std::env::var("PLAY_KITCHEN").ok().and_then(|it| it.parse().ok()).unwrap_or(0.0),
            sun: None,
            lens: None,
            company: None,
            films: false,
            stops: 0.0,
            filter: 0.0,
            drained: 0.0,
            cut: cut::Cut::new(gpu, output_format),
            frost: None,
            hand: None,
            light_layouts: [frame_layout, light_layout],
            lamps: Vec::new(),
            glowing: Vec::new(),
            shining,
        }
    }

    /// Starts to grow what belongs to these groups within `reach` of a place, whatever
    /// the camera sees, for the physics of Play. Some frames later
    /// [`Renderer::gathered_plants`] has it.
    pub fn gather_plants(&self, gpu: &Gpu, scene: &Scene, place: Vec2, reach: f32, groups: &[Group]) -> Option<Gathering> {
        self.plants.gather(gpu, scene, place, reach, groups)
    }

    pub fn gathered_plants(&self, gpu: &Gpu, gathering: &Gathering) -> Option<Vec<(Instance, &Form)>> {
        self.plants.gathered(gpu, gathering)
    }

    /// Which squares of the world rice grows in, row by row from the north, and
    /// how many there are in a row. It takes some frames until that is known.
    pub fn rice(&self) -> Option<Arc<(usize, Vec<bool>)>> {
        self.plants.tilled().cloned()
    }

    /// The trees that lie on the ground in Play or are on their way down, from the next
    /// frame on. All others stand.
    pub fn set_felled(&mut self, trees: &[Felled]) {
        self.plants.set_felled(trees);
    }

    /// What moves in Play, built for the next frame, or nothing. Leaves of doors among it are left out of
    /// their buildings.
    pub fn set_movers(&mut self, gpu: &Gpu, mesh: &studio_town::Mesh, movers: &[Mover]) {
        self.actors.set(gpu, mesh, movers);
        self.towns.leave_out(&mesh.leaves);
        self.props.set(&mesh.props);
        self.glowing.clone_from(&mesh.lamps);
    }

    /// Takes in a model of a car, and returns the number that poses know it by.
    pub fn add_car(&mut self, gpu: &Gpu, model: &studio_assets::cars::Model) -> usize {
        self.cars.add(gpu, model)
    }

    /// Takes in all cars of the library. The number of each is its place in the list.
    pub fn load_cars(
        &mut self,
        gpu: &Gpu,
        path: &std::path::Path,
    ) -> Result<Vec<(studio_assets::cars::Model, studio_assets::garage::Size)>, String> {
        self.cars.load(gpu, path)
    }

    /// The cars in Play as they are in the next frame, with what has come off them.
    pub fn set_cars(&mut self, gpu: &Gpu, poses: &[studio_assets::cars::CarPose]) {
        self.cars.set(gpu, poses);
    }

    /// Everything that burns, has exploded or is black from that in the next frame, at the time that
    /// [`View::time`] counts.
    pub fn set_blaze(&mut self, gpu: &Gpu, time: f32, flames: &[Flame], blasts: &[Blast], scorches: &[Scorch]) {
        self.blazes.set(gpu, time, flames, blasts, scorches);
    }

    /// Replaces the sparks that fly on their own, and not up out of a flame.
    pub fn sparkle(&mut self, sparks: &[Spark]) {
        self.blazes.sparkle(sparks);
    }

    /// The bones and moves of everybody in the library, by the numbers that poses
    /// know them by.
    pub fn rigs(&self) -> Vec<Arc<studio_assets::people::Rig>> {
        self.people.rigs()
    }

    /// What the player can put on, by the places in the list that poses know it by.
    pub fn garments(&self) -> &[studio_assets::people::wardrobe::Garment] {
        self.people.garments()
    }

    /// The people in Play as they are in the next frame.
    pub fn set_people(&mut self, poses: &[studio_assets::people::PersonPose]) {
        self.people.set(poses);
    }

    /// What everybody in the streets looks like, by the numbers that walkers know them by.
    pub fn looks(&self) -> Vec<studio_assets::crowd::Look> {
        self.crowd.looks()
    }

    /// The people in the streets as they are in the next frame.
    pub fn set_crowd(&mut self, mut passers: studio_assets::crowd::Passers) {
        self.club.set_glasses(std::mem::take(&mut passers.glasses));
        self.crowd.set(passers);
    }

    /// How many beats the music in the club has had, for its lamps.
    pub fn set_beat(&mut self, beat: f32) {
        self.club.set_beat(Some(beat));
    }

    /// How much of the tail above the doors of Merak is lit, from 0 to 1. Its feathers come on
    /// one after the other. With nothing they do as the sun goes down.
    pub fn set_merak(&mut self, lit: Option<f32>) {
        self.tail = lit;
    }

    /// How far the door between the kitchen of Merak and its yard is open, from 0 to 1.
    pub fn set_merak_kitchen(&mut self, open: f32) {
        self.kitchen = open.clamp(0.0, 1.0);
    }

    pub fn set_weather(&mut self, cover: f32, rain: f32, wet: f32, exposed: f32) {
        self.weather = vec4(cover, rain, wet, exposed);
    }

    /// Takes the place of the scene's sun, until it is `None` again. It may move a little
    /// in every frame, or jump.
    pub fn set_sun(&mut self, sun: Option<Sun>) {
        self.sun = sun;
    }

    /// Where the sun of a scene stands now: ask this for whatever follows the time of day.
    pub fn sun(&self, scene: &Scene) -> Sun {
        self.sun.unwrap_or(scene.sun)
    }

    /// Makes what is closer or further away than something unsharp, until it is `None` again.
    pub fn set_lens(&mut self, lens: Option<Lens>) {
        self.lens = lens;
    }

    /// The car that somebody sits in: shadows keep still on it while the camera goes along. And
    /// whether this is a `film`, in which something fast may be anywhere in the picture.
    pub fn set_company(&mut self, place: Option<Vec3>, film: bool) {
        (self.company, self.films) = (place, film);
    }

    /// By how many stops pictures are brighter than the eye wants them, or darker below 0.
    pub fn set_exposure(&mut self, stops: f32) {
        self.stops = stops;
    }

    /// How much of what the glass of cars mirrors is taken away, from 0 to 1, as by a filter on
    /// the lens.
    pub fn set_filter(&mut self, share: f32) {
        self.filter = share;
    }

    /// How much of its colours the picture loses, from 0 to 1. It gets harder meanwhile and dark in its corners, and from
    /// 1 to 2 all of it turns as red as blood.
    pub fn set_drained(&mut self, share: f32) {
        self.drained = share;
    }

    /// The camera jumps: nothing of the last picture is left in the next one. If it is to
    /// fade out over the next ones, it is kept for [`Renderer::set_fade`]. Call this before
    /// anything of the next picture is drawn.
    pub fn cut(&mut self, gpu: &Gpu, fades: bool) {
        self.cut.share = 0.0;
        let Some(history) = &mut self.history else { return };
        if fades && history.seen_from.is_some() {
            let (pipeline, group) = (&self.output_pipeline, &history.shows[history.latest]);
            self.cut.keep(gpu, history.size, |pass| {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
            });
        }
        (history.seen_from, history.still) = (None, 0);
        // The eye looks somewhere else, and need not get used to it.
        gpu.queue.write_buffer(&self.glow.eye, 0, &[0; glow::EYE_BYTES as usize]);
    }

    /// How much of the picture before the last cut is still seen, from 0 to 1.
    pub fn set_fade(&mut self, share: f32) {
        self.cut.share = share;
    }

    /// Lamps for the next frames, besides those that cars, buildings and roads bring with
    /// them. They replace the ones from the last call.
    pub fn set_lamps(&mut self, lamps: &[Lamp]) {
        self.lamps.clear();
        self.lamps.extend_from_slice(lamps);
    }

    /// Takes them away again, and the waves that they made. The sun is that of the scene
    /// again.
    pub fn clear_movers(&mut self) {
        self.weather = Vec4::ZERO;
        self.sun = None;
        (self.lens, self.stops, self.filter, self.drained) = (None, 0.0, 0.0, 0.0);
        self.cut.forget();
        (self.tail, self.kitchen) = (None, 0.0);
        self.lamps.clear();
        self.glowing.clear();
        self.actors.clear();
        self.towns.leave_out(&[]);
        self.props.clear();
        self.cars.clear();
        self.blazes.clear();
        self.people.clear();
        self.crowd.clear();
        self.club.set_glasses(Vec::new());
        self.club.set_beat(None);
        self.water.ripples.settle();
        self.water.fans.clear();
        self.plants.set_felled(&[]);
    }

    /// Moves the waves on that cars and people make in water.
    pub fn stir_water(&mut self, gpu: &Gpu, stir: &Stir<'_>) {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.water.ripples.stir(gpu, &mut encoder, stir);
        gpu.queue.submit([encoder.finish()]);
    }

    /// Throws drops into the air, at the time that [`View::time`] counts.
    pub fn splash(&mut self, gpu: &Gpu, time: f32, sprays: &[Spray]) {
        self.water.splashes.throw(gpu, time, sprays);
        self.water.ripples.fall(sprays);
    }

    /// Lets sheets of water stand in the air, at the time that [`View::time`] counts. Has to be told
    /// in every frame what has left the water since the one before.
    pub fn fan_out(&mut self, gpu: &Gpu, time: f32, ribs: &[Rib]) {
        self.water.fans.go_on(gpu, time, ribs);
    }

    /// Takes the prepared textures and models from a folder, and those that a
    /// project brings along. Until then, and if that fails, the ground has plain
    /// colours and nothing grows on it.
    pub fn load(
        &mut self,
        gpu: &Gpu,
        library: &Path,
        project: &[(String, PathBuf)],
    ) -> Result<(), String> {
        self.towns.load(gpu, library)?;
        self.club.load(library);
        self.load_props(gpu, library)?;
        // Nor has one from before anything burnt any pictures of that, and one from before films were its model
        // has too few of them. All else is worth having without.
        let blaze = library.join(studio_assets::blaze::FILE);
        if blaze.exists()
            && let Err(problem) = self.blazes.load(gpu, &blaze)
        {
            eprintln!("Fire stays without its pictures: {problem}");
        }
        let adverts = library.join(studio_assets::screens::FILE);
        if adverts.exists()
            && let Err(problem) = self.screens.load(&adverts)
        {
            eprintln!("The screens in the streets stay dark: {problem}");
        }
        self.load_people(gpu, library)?;
        if let Some(hand) = studio_assets::hand::open(&library.join(studio_assets::hand::FILE))? {
            let [frame, light] = &self.light_layouts;
            self.hand = Some(hand::Hand::new(gpu, [frame, light], &self.glow.eye, self.output_format, &hand)?);
        }
        self.load_land(gpu, library, project)
    }

    /// Takes only what the ground is made of from that folder, and what grows and lies on it.
    pub fn load_land(&mut self, gpu: &Gpu, library: &Path, project: &[(String, PathBuf)]) -> Result<(), String> {
        self.ground.load(gpu, library)?;
        self.plants.load(gpu, library, project)
    }

    /// Takes only the things from that folder that stand around, or that somebody holds.
    pub fn load_props(&mut self, gpu: &Gpu, library: &Path) -> Result<(), String> {
        let props = library.join(studio_assets::props::FILE);
        // A library from before there were any still works.
        if props.exists() { self.props.load(gpu, &props) } else { Ok(()) }
    }

    /// Takes only the people from that folder. There may be nobody in it.
    pub fn load_people(&mut self, gpu: &Gpu, library: &Path) -> Result<(), String> {
        self.people.load(gpu, library)?;
        // A library from before there were people in the streets still works.
        if library.join(studio_assets::crowd::FILE).exists() {
            self.crowd.load(gpu, library)?;
        }
        Ok(())
    }

    /// A picture of every asset, for the interface.
    /// What the ground is made of, as it was baked for the last frame drawn.
    pub fn splat(&self) -> &Splat {
        &self.splat
    }

    pub fn portraits(&self) -> &[Portrait] {
        self.plants.portraits()
    }

    /// About how many there are of each planting that is shown, in the whole world.
    pub fn census(&mut self, gpu: &Gpu, world: World<'_>) -> Vec<(Id, u64)> {
        // All that growing has to know of the frame. The next picture replaces it.
        let uniforms = FrameUniforms {
            half_size: world.heights.size() * 0.5,
            spacing: world.terrain.spacing(),
            ..bytemuck::Zeroable::zeroed()
        };
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&uniforms));
        self.roads.follow(gpu, self.towns.with_paths(world.roads));
        self.plants
            .census(gpu, &world, &self.roads.lists, &self.towns)
    }

    /// The buildings, poles and cables of the scene drawn last, as far as they
    /// are known.
    pub fn settled(&self) -> &Arc<Settled> {
        self.towns.settled()
    }

    /// Whether parts of a town are still being built.
    pub fn is_building(&self) -> bool {
        self.towns.is_busy()
    }

    /// The last frame’s unlit ground colours and terrace offsets, north first.
    pub fn bake_ground(&self, gpu: &Gpu, origin: Vec2, width: f32, cells: u32) -> (Vec<u8>, Vec<u8>) {
        self.ground.bake_tile(gpu, [&self.frame_group, &self.light_group, self.plants.group()], origin, width, cells)
    }

    /// Run immediately after drawing the finished world.
    pub fn bake_plants(&self, gpu: &Gpu, scene: &Scene, heights: &HeightField) -> Result<BakedPlants, String> {
        self.plants.bake(gpu, scene, heights, &self.towns)
    }

    /// The forms of every plant, rock and model that was loaded.
    pub fn forms(&self) -> &[Form] {
        self.plants.forms()
    }

    /// What [`Renderer::picture`] returns and [`Renderer::show`] draws onto.
    pub fn output_format(&self) -> wgpu::TextureFormat {
        self.output_format
    }

    /// Draws the scene into the renderer's own image, `size` pixels large.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        world: World<'_>,
        view: &View,
        size: UVec2,
        timer: Option<&GpuTimer>,
    ) {
        let camera = &view.camera;
        let heights = world.heights;
        let aspect = size.x as f32 / size.y as f32;
        let heavens = Heavens::of(self.sun(world.scene));
        let sun = heavens.light();
        let steady = frame::view_projection(camera, aspect);
        // The camera shakes by less than a pixel, differently in every frame, so
        // that frames blended together see between the pixels.
        self.frame_count = self.frame_count.wrapping_add(1);
        let shake = if view.blended {
            let index = self.frame_count % 16 + 1;
            (Vec2::new(halton(index, 2), halton(index, 3)) - 0.5) * 2.0 / size.as_vec2()
        } else {
            Vec2::ZERO
        };
        let view_projection = Mat4::from_translation(vec3(shake.x, shake.y, 0.0)) * steady;
        let half_height = (camera.fov * 0.5).tan();
        let reach = ground::finest_reach(half_height);
        let visible = Volume::new(view_projection);
        let mut seen = Selection::new(heights, camera.eye, reach, &visible);
        seen.open(&world.roads.tunnel_boxes());
        let range = seen.depths(camera.eye, camera.forward());
        // The shadow of something fast has to keep up, seen from far away through a long lens.
        let plays = view.sky_engine && !self.films;
        let patient = view.blended && !view.settled;
        let focus = self.lens.map(|it| it.focus);
        // Where the maps end must not depend on where somebody looks.
        let range = if plays { (range.0, furthest(camera.eye, heights.size())) } else { range };
        let (cascades, casts) = self.turns.next((camera, aspect), sun, range, focus, (plays, patient), self.company);
        let casting: [Selection; CASCADES] = std::array::from_fn(|index| {
            if !casts[index] {
                return Selection::default();
            }
            let start = index.checked_sub(1).map_or(0.0, |before| cascades[before].gives_way());
            Selection::beyond(start, heights, camera.eye, reach, &Volume::new(cascades[index].matrix))
        });
        // Through a long lens everything is closer.
        let zoom = (NORMAL_LENS / half_height).max(1.0);
        self.towns
            .follow(gpu, &world, camera.eye, zoom, &cascades, view.settled);
        self.club.follow(gpu, self.towns.settled(), camera.eye, &view_projection, (zoom, view.time, heavens.sun.y), view.settled);
        self.people.follow(gpu, camera.eye, size.y as f32 / (2.0 * half_height));
        self.cars.follow(camera.eye, size.y as f32 / (2.0 * half_height), view.time);
        self.below.set(gpu, self.cars.stood());
        self.blazes.follow(gpu, camera, &visible);
        // From here on there are paths between the houses, too.
        let roads = self.towns.with_paths(world.roads).clone();
        let world = World { roads: &roads, ..world };
        self.roads.follow(gpu, world.roads);
        self.kinds.follow(&world, self.plants.tilled());
        seen.simplify(&self.kinds, heights);
        let mut views = vec![&seen];
        views.extend(&casting);
        let batches = self.ground.upload(gpu, &views);
        self.built.follow(gpu, &world, view.settled);
        self.built.look_closely(gpu, &world, camera.eye, zoom, view.settled);
        self.water.upload(gpu, &world, view, aspect, &visible);
        let standing = self.towns.settled().lamps.iter().chain(&self.built.lamps);
        let lit = self.tail.unwrap_or(((0.135 - heavens.sun.y) / 0.06).clamp(0.0, 1.0));
        let merak = self.towns.lights_of_merak(lit, self.kitchen);
        let moving = self.cars.lamps.iter().chain(&self.lamps).chain(&self.glowing).chain(&merak);
        self.screens.follow(gpu, &self.towns.settled().screens, (camera.eye, &visible), heavens.evening, view.time, view.settled);
        self.shining.follow(gpu, [camera.eye, camera.forward()], &visible, &heavens, standing.chain(moving), &self.screens.shining);
        // Whoever stands in the light of a lamp that throws shadows is drawn into its map.
        let mirrored = self.club.mirrored().map(|it| &it.volume);
        let shades = &self.shining.shades;
        let weather = if view.sky_engine { self.weather } else { Vec4::ZERO };
        let wind = Wind::at(view.time, weather.y);
        let passed = self.history.as_ref().map_or(0.0, |it| (view.time - it.time).clamp(0.0, 0.1));
        self.crowd.follow(gpu, camera.eye, size.y as f32 / (2.0 * half_height), [Some(&visible), mirrored], &cascades, shades, (&wind, passed));
        let rain = if self.club.closed() { [0.0; 2] } else { [weather.y, weather.w] };
        self.rain.follow(gpu, camera, &wind, rain, passed);
        let standing = self.towns.props().filter(|_| !self.club.closed());
        let lens = (camera.eye, size.y as f32 / (2.0 * half_height));
        self.props.follow(gpu, standing, lens, &visible, (&cascades, casts, shades), view.time);

        let cover = world.scene.clouds + (1.0 - world.scene.clouds) * weather.x;
        let moment = dome::Moment { eye: camera.eye, time: view.time, sun, faint: heavens.faint, cover };
        let [day, moon, lamps] = heavens.uniforms();
        let aloft = wind::ALOFT * view.time * wind::TRADE;
        let uniforms = FrameUniforms {
            weather,
            view_projection,
            eye: camera.eye,
            half_size: heights.size() * 0.5,
            right: camera.right() * half_height * aspect,
            spacing: world.terrain.spacing(),
            up: camera.up() * half_height,
            floor: floor(heights),
            forward: camera.forward(),
            grid: f32::from(view.grid),
            sun,
            reach,
            sea: world.scene.sea.unwrap_or(-1.0e6),
            snow: f32::from(world.scene.sea.is_none()),
            haze: f32::from(!view.clear_air),
            time: view.time,
            brush: view.brush.map_or(Vec4::ZERO, |ring| {
                vec4(ring.at.x, ring.at.y, ring.radius, ring.inner)
            }),
            cascades,
            clouds: vec4(
                cover,
                f32::from(view.sky_engine),
                frame::NEAR,
                (self.frame_count % 64) as f32,
            ),
            domes: if view.sky_engine { self.dome.plan(gpu, moment, view.settled) } else { [Vec4::ZERO; 2] },
            lens: vec4(f32::from(view.settled), aspect, f32::from(self.club.indoors()), self.shining.glare),
            day,
            moon,
            lamps,
            bank: self.towns.bank(),
            tail: self.towns.tail().map_or(Vec4::ZERO, |at| at.extend(lit)),
            hinge: self.towns.hinge().map_or(Vec4::ZERO, |at| {
                let turned = -1.8 * self.kitchen;
                vec4(at.x, at.y, turned.sin(), turned.cos())
            }),
            film: vec4(self.stops, self.filter, self.stops.exp2(), self.drained),
            wind: vec4(wind.way.x, wind.way.y, wind.speed, passed),
            gone: vec4(wind.gone.x, wind.gone.y, aloft.x, aloft.y),
        };
        gpu.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&uniforms));
        if let Some(it) = self.club.mirrored() {
            gpu.queue.write_buffer(&self.mirror, 0, bytemuck::bytes_of(&it.frame(uniforms)));
        }
        for shade in &self.shining.shades {
            let own = FrameUniforms { cascades: [shade.cascade; CASCADES], sun: -shade.way, ..uniforms };
            gpu.queue.write_buffer(&self.lamp_frames[shade.layer].0, 0, bytemuck::bytes_of(&own));
        }

        if self.image.as_ref().is_none_or(|image| image.size != size) {
            self.image = Some(self.new_image(gpu, size));
        }
        let image = self.image.as_ref().expect("it was just made");

        self.sky.update(
            &mut encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("sky maps"),
                timestamp_writes: timer.map(GpuTimer::first_pass),
            }),
            sky::Weather {
                time: view.time,
                // In Play the map shows the clouds themselves, and not their shadows.
                sun: if view.sky_engine { Vec3::ZERO } else { sun },
                clouds: cover,
                sky_engine: view.sky_engine,
                size: heights.size(),
            },
        );
        if view.sky_engine {
            self.dome.update(&mut encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("clouds"),
                timestamp_writes: timer.and_then(|it| it.compute_pass("clouds")),
            }));
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("waves"),
                timestamp_writes: timer.and_then(|it| it.compute_pass("waves")),
            });
            self.water.stir(gpu, &mut pass, view.time);
        }
        if self.water.nets {
            self.water.caustics.cast(encoder, timer.and_then(|it| it.render_pass("caustics")));
        }
        let usual = if view.usual == 0 { size.y } else { view.usual };
        let pixels = [size.y, usual].map(|it| it as f32 / (2.0 * half_height));
        let volumes = (&visible, &cascades, casts);
        self.plants.grow(
            gpu,
            encoder,
            (&world, &self.roads.lists, &self.towns),
            camera.eye,
            volumes,
            pixels,
        );
        // Where trees stand decides where leaves fall, so the ground follows them.
        self.splat
            .follow(gpu, encoder, &world, self.plants.cover());
        self.ground
            .show(gpu, world.terrain, &self.roads.lists, &self.splat, &self.towns);
        let cause = land::Cause {
            heights: world.terrain.height_map().clone(),
            revision: world.revision,
            splat: self.splat.generation(),
            cover: self.plants.cover().1,
            lots: self.towns.map.clone(),
        };
        self.water.land.follow(
            gpu,
            encoder,
            &self.ground,
            [&self.frame_group, &self.light_group, self.plants.group()],
            (cause, heights.size()),
            view.settled,
        );
        for (index, (map, batch)) in self.shadow_maps.iter().zip(&batches[1..]).enumerate() {
            if !casts[index] {
                continue;
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadows"),
                timestamp_writes: timer.and_then(|it| it.render_pass("shadows")),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: map,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            pass.set_bind_group(2, &self.nothing, &[]);
            pass.set_bind_group(3, self.plants.group(), &[]);
            self.ground.draw_shadow(&mut pass, batch);
            let seen = Volume::new(cascades[index].matrix);
            let map = Some(Map::of(index, &cascades[index]));
            self.built
                .draw_shadow(&mut pass, camera.eye, &seen, index as u32);
            self.towns
                .draw_shadow(&mut pass, &cascades[index], index as u32);
            self.actors
                .draw(&mut pass, self.towns.pipeline(false), Some(index as u32));
            let cars = self.cars.draw(&mut pass, &seen, map);
            let crowd = self.crowd.draw(&mut pass, Some(index));
            let club = self.club.draw_shadow(&mut pass, &cascades[index], index as u32);
            let props = self.props.draw(&mut pass, Some(index));
            if self.people.draw(&mut pass, &seen, map) || cars || crowd || club || props {
                pass.set_bind_group(3, self.plants.group(), &[]);
            }
            self.plants.draw_shadow(&mut pass, index);
        }
        // The ground is not in the maps of lamps: nothing of it could shade the rest.
        for (index, shade) in self.shining.shades.iter().enumerate() {
            let maps = [&self.lamp_rests[shade.layer], &self.lamp_maps[shade.layer]];
            let groups = [Some(&self.lamp_frames[shade.layer].1), self.ground.group(), Some(&self.nothing), Some(self.plants.group())];
            let times = || timer.and_then(|it| it.render_pass("lamps"));
            if shade.rests {
                let mut pass = lamps::pass(encoder, maps[0], false, groups, times());
                self.built.draw_shadow(&mut pass, camera.eye, shade.volume(), 0);
                self.towns.draw_lamp_shadow(&mut pass, shade);
                let club = self.club.draw_shadow(&mut pass, &shade.cascade, 0);
                if self.props.draw_lamp_shadow(&mut pass, index, false) || club {
                    pass.set_bind_group(3, self.plants.group(), &[]);
                }
                self.plants.draw_lamp_shadow(&mut pass);
            }
            // What moves comes on top of that in every frame: a shadow that is where its car was a
            // frame ago flickers on the car itself.
            lamps::rest(encoder, maps, shade.layer);
            let mut pass = lamps::pass(encoder, maps[1], true, groups, times());
            self.actors.draw(&mut pass, self.towns.pipeline(false), Some(0));
            self.cars.draw_lamp_shadow(&mut pass, shade);
            self.crowd.draw_lamp_shadow(&mut pass, index);
            self.props.draw_lamp_shadow(&mut pass, index, true);
            self.people.draw(&mut pass, shade.volume(), Some(Map::of(0, &shade.cascade)));
        }

        if let Some(it) = self.rain.looks_down(gpu, uniforms) {
            let groups = [Some(it.group), self.ground.group(), Some(&self.nothing), Some(self.plants.group())];
            let mut pass = lamps::pass(encoder, it.map, false, groups, timer.and_then(|it| it.render_pass("rain")));
            self.built.draw_shadow(&mut pass, camera.eye, &it.seen, 0);
            self.towns.draw_roofs(&mut pass, &it.seen);
            self.club.draw_shadow(&mut pass, &it.cascade, 0);
        }

        // Behind the walls of a room without windows nobody sees the world.
        let open = !self.club.closed();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            timestamp_writes: timer.and_then(|it| it.render_pass("scene")),
            color_attachments: &[resolved(&image.edges, if open { &image.bare } else { &image.solid }, wgpu::Color::BLACK)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &image.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    // Water has to know what lies below it, and blending frames
                    // finds out where each pixel was before.
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(2, &self.light_group, &[]);
        pass.set_bind_group(3, self.plants.group(), &[]);
        pass.set_bind_group(1, self.ground.group(), &[]);
        if self.club.draw(&mut pass) {
            pass.set_bind_group(3, self.plants.group(), &[]);
        }
        if open {
            self.ground.draw(&mut pass, &batches[0]);
            self.built.draw(&mut pass, camera.eye, &visible);
            self.towns.draw(&mut pass, &visible);
            if self.screens.draw(&mut pass) {
                pass.set_bind_group(3, self.plants.group(), &[]);
            }
        }
        self.actors.draw(&mut pass, self.towns.pipeline(true), None);
        let cars = self.cars.draw(&mut pass, &visible, None);
        let crowd = self.crowd.draw(&mut pass, None);
        let props = self.props.draw(&mut pass, None);
        let mut others = self.people.draw(&mut pass, &visible, None) || cars || crowd || props;
        if let Some(it) = self.club.mirrored() {
            pass.set_bind_group(0, &self.mirror_group, &[]);
            self.crowd.draw_mirrored(&mut pass);
            self.people.draw_mirrored(&mut pass, &it.volume);
            self.club.draw_mirrored(&mut pass);
            pass.set_bind_group(0, &self.frame_group, &[]);
            others = true;
        }
        if others {
            pass.set_bind_group(3, self.plants.group(), &[]);
        }
        if open {
            self.plants.draw(&mut pass);
        }
        pass.set_pipeline(&self.sky_pipeline);
        pass.draw(0..3, 0..1);
        self.people.draw_hairs(&mut pass, &visible);
        drop(pass);
        if open {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ground"),
                timestamp_writes: timer.and_then(|it| it.render_pass("ground")),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &image.solid,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations::default(),
                })],
                ..Default::default()
            });
            pass.set_bind_group(0, &self.frame_group, &[]);
            pass.set_bind_group(2, &self.light_group, &[]);
            self.ground.colour(gpu, &mut pass, [&image.bare, &image.depth], self.plants.on_ground());
            self.below.draw(gpu, &mut pass, &image.depth, &visible);
            self.blazes.scorch(gpu, &mut pass, &image.depth, &visible);
        }
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("closest things"),
                timestamp_writes: timer.and_then(|it| it.compute_pass("closest")),
            });
            self.water.nearest.find(&mut pass, &image.closest);
        }
        let water_group = self.water.group(gpu, &image.solid, &image.depth, &image.closest);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water"),
            timestamp_writes: timer.and_then(|it| it.render_pass("water")),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &image.light,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &image.surface,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(1, self.ground.group(), &[]);
        pass.set_bind_group(2, &self.light_group, &[]);
        pass.set_bind_group(3, &water_group, &[]);
        self.water.fill(&mut pass);
        let lids = self.props.draw_lids(&mut pass);
        if self.cars.draw_lids(&mut pass, &visible) || lids {
            pass.set_bind_group(3, &water_group, &[]);
        }
        self.water.draw(&mut pass, &self.built.flowing(), view.time);
        self.towns
            .draw_cables(&mut pass, camera.eye, zoom, &visible);
        self.towns.draw_panes(&mut pass, &visible);
        self.actors.draw_panes(&mut pass, self.towns.glazing());
        self.cars.draw_panes(&mut pass, &visible, camera.eye);
        self.club.draw_panes(&mut pass);
        self.blazes.draw(gpu, &mut pass, &image.depth);
        if open {
            pass.set_bind_group(3, &water_group, &[]);
            self.shining.draw(&mut pass);
        }
        drop(pass);
        let shown = if view.shown == UVec2::ZERO {
            size
        } else {
            view.shown
        };
        self.remember(gpu, encoder, (steady, shake), shown, view, timer);
    }

    /// Blends the frame that was just drawn into the history.
    fn remember(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        (steady, shake): (Mat4, Vec2),
        shown: UVec2,
        view: &View,
        timer: Option<&GpuTimer>,
    ) {
        let image = self.image.as_ref().expect("the frame was just drawn");
        let fits = |history: &History| {
            history.size == shown && history.of_image == image.size && history.sky_engine == view.sky_engine
        };
        if !self.history.as_ref().is_some_and(fits) {
            // What the frames before showed is still true if they were only drawn at another size.
            let before = self.history.take().filter(|it| it.size == shown && it.sky_engine == view.sky_engine);
            self.history = Some(self.new_history(gpu, shown, view.sky_engine, before));
        }
        let history = self.history.as_mut().expect("it was just made");
        if view.sky_engine {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("skyEngine"),
                timestamp_writes: timer.and_then(|it| it.render_pass("effects")),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &history.effects,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations::default(),
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.effects_pipeline);
            pass.set_bind_group(0, &history.effects_input, &[]);
            pass.draw(0..3, 0..1);
        }
        let first = !view.blended || history.seen_from.is_none();
        // Standing still, frames gather until the picture is as good as it gets,
        // unless something moves in it. All frames of a photo show the same moment,
        // so nothing in them has moved since the one before.
        let moved = self.actors.moved()
            || self.people.moved()
            || self.crowd.moved()
            || self.club.is_lively()
            || self.cars.movers().iter().chain(self.props.movers()).any(Mover::moves);
        let still = history
            .seen_from
            .is_some_and(|before| before.abs_diff_eq(steady, 1e-6))
            && (view.settled || !moved);
        history.still = if still {
            history.still.saturating_add(1)
        } else {
            0
        };
        let fresh = if history.still > 0 {
            (1.0 / (history.still as f32 + 1.0)).max(1.0 / 64.0)
        } else {
            0.1
        };
        let near = bodies(self.people.limbs()).chain(things(self.actors.movers())).chain(bodies(self.people.movers()));
        let all = near.chain(things(self.cars.movers())).chain(things(self.props.movers())).chain(bodies(self.crowd.movers()));
        let moving = actors::blend(all.filter(|_| !view.settled), steady);
        let way = SWINGS_ALONG * Wind::at(view.time, 0.0).way;
        let uniforms = BlendUniforms {
            before: history.seen_from.unwrap_or(steady),
            back: steady.inverse(),
            shake,
            fresh,
            first: f32::from(first),
            still: f32::from(still),
            _pad: 0.0,
            effects: f32::from(view.sky_engine),
            animated: f32::from(view.time != history.time),
            // All frames of a photo show the same moment: nothing has swung between them.
            swings: if view.settled { Vec4::ZERO } else { vec4(way.x, 1.0, way.y, 0.0) },
            moving,
        };
        gpu.queue
            .write_buffer(&self.blend, 0, bytemuck::bytes_of(&uniforms));
        history.time = view.time;
        history.seen_from = Some(steady);
        let next = 1 - history.latest;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("history"),
            timestamp_writes: timer.and_then(|it| it.render_pass("history")),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &history.frames[next],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.history_pipeline);
        pass.set_bind_group(0, &history.blends[next], &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        history.latest = next;
        if let Some(halo) = &history.halo {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("glow"),
                timestamp_writes: timer.and_then(|it| it.compute_pass("glow")),
            });
            self.glow.shine(&mut pass, halo, next);
        }
        if let Some(lens) = self.lens.filter(|_| history.halo.is_some()) {
            self.softener.set(gpu, lens, shake);
            if history.soft.is_none() {
                let soft = self.softener.of(gpu, &self.smooth, &history.frames, [&image.depth, &image.surface], [history.size, image.size]);
                let mut others = finishing([&self.frame, &self.glow.eye, &self.blazes.bends], &self.smooth, image, history.halo.as_ref(), &history.effects);
                let [behind, before, unsharp] = [&soft.behind, &soft.before, &soft.unsharp].map(wgpu::BindingResource::TextureView);
                others.extend([(8, self.softener.lens.as_entire_binding()), (9, behind), (10, before), (11, unsharp)]);
                let groups = shows(&gpu.device, &self.focused_pipeline, &history.frames, &others);
                history.soft = Some((soft, groups));
            }
            let (soft, _) = history.soft.as_ref().expect("it was just made");
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("lens"),
                timestamp_writes: timer.and_then(|it| it.compute_pass("lens")),
            });
            self.softener.soften(&mut pass, soft, next);
        }
    }

    /// How many frames in a row have been blended without the camera moving.
    pub fn still_frames(&self) -> u32 {
        self.history.as_ref().map_or(0, |history| history.still)
    }

    /// One that goes on with the frames of the one before, if there is one.
    fn new_history(&self, gpu: &Gpu, size: UVec2, sky_engine: bool, before: Option<History>) -> History {
        let device = &gpu.device;
        let image = self.image.as_ref().expect("the frame was just drawn");
        let frame = |label| {
            image_texture(
                device,
                label,
                size,
                LIGHT_FORMAT,
                1,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default())
        };
        let (latest, seen_from, still, time) = before.as_ref().map_or((0, None, 0, 0.0), |it| (it.latest, it.seen_from, it.still, it.time));
        let (frames, halo) = before.map(|it| (it.frames, it.halo)).unwrap_or_else(|| {
            let frames = [frame("history"), frame("history, other")];
            let halo = sky_engine.then(|| self.glow.of(gpu, &self.frame, &self.smooth, &frames, size));
            (frames, halo)
        });
        // The editor needs only something to bind.
        let extent = if sky_engine { (image.size + 1) / 2 } else { UVec2::ONE };
        let effects = image_texture(
            device, "skyEngine", extent, LIGHT_FORMAT, 1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        ).create_view(&Default::default());
        let effects_input = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skyEngine"),
            layout: &self.effects_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.frame.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&image.light) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&image.depth) },
            ],
        });
        let blend = |written: usize| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("blend of frames"),
                layout: &self.history_pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&image.light),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&image.depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&frames[1 - written]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(&self.smooth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: self.blend.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&effects),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::TextureView(&image.surface),
                    },
                ],
            })
        };
        let shown = finishing([&self.frame, &self.glow.eye, &self.blazes.bends], &self.smooth, image, halo.as_ref(), &effects);
        History {
            size,
            blends: [blend(0), blend(1)],
            shows: shows(device, &self.output_pipeline, &frames, &shown),
            rains: sky_engine.then(|| self.rain.groups(gpu, &frames, &shown)),
            frames,
            latest,
            seen_from,
            still,
            of_image: image.size,
            sky_engine,
            time,
            effects,
            effects_input,
            halo,
            soft: None,
        }
    }

    /// Scales the image drawn last into the viewport set on `pass`.
    pub fn show(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(history) = &self.history {
            let (pipeline, groups) = match &history.soft {
                Some((_, groups)) if self.lens.is_some() => (&self.focused_pipeline, groups),
                _ => (&self.output_pipeline, &history.shows),
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &groups[history.latest], &[]);
            pass.draw(0..3, 0..1);
            if let Some(rains) = &history.rains {
                self.rain.draw(pass, [&rains[history.latest], &self.nothing, &self.light_group]);
            }
            self.cut.show(pass, history.size);
        }
    }

    /// Blurs the picture that [`Renderer::show`] shows, which is as wide and high as `shown`, for
    /// cards of glass that lie on it. Returns it with a number, which changes when it is another
    /// texture than before.
    pub fn frost(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, shown: UVec2) -> (u32, &wgpu::TextureView) {
        let mut frost = self.frost.take().unwrap_or_else(|| frost::Frost::new(gpu, self.output_format));
        frost.blur(gpu, encoder, shown, |pass| self.show(pass));
        let frost = self.frost.insert(frost);
        (frost.made, frost.picture())
    }

    /// What the interface draws the page on that his phone shows, `size` pixels large. Nothing if
    /// the library has no hand that holds it.
    pub fn page(&mut self, gpu: &Gpu, size: UVec2) -> Option<wgpu::TextureView> {
        self.hand.as_mut().map(|it| it.page(gpu, size))
    }

    /// Draws his hand with the phone into a picture of `size` pixels, after the world.
    pub fn hold(&mut self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, grip: &Grip, size: UVec2) {
        if let Some(hand) = &mut self.hand {
            hand.draw(gpu, encoder, [&self.frame_group, &self.light_group], grip, size);
        }
    }

    /// The picture of his hand, for the interface, with a number that changes when it is another
    /// texture than before.
    pub fn hand(&mut self, gpu: &Gpu) -> Option<(u32, wgpu::TextureView)> {
        let hand = self.hand.as_mut()?;
        let picture = hand.picture(gpu).clone();
        Some((hand.made, picture))
    }

    /// Draws a picture on its own and returns its pixels in the output format, from the top.
    pub fn picture(&mut self, gpu: &Gpu, world: World<'_>, view: &View, size: UVec2) -> Vec<u8> {
        self.photo(gpu, world, view, size, 1)
    }

    /// Like [`Renderer::picture`], but with `frames` frames from a camera that
    /// shakes by less than a pixel, gathered into one. Edges and leaves get
    /// smooth, as if the picture were drawn many times larger.
    pub fn photo(
        &mut self,
        gpu: &Gpu,
        world: World<'_>,
        view: &View,
        size: UVec2,
        frames: u32,
    ) -> Vec<u8> {
        // A picture shows everything as it is, in every frame that goes into it.
        let view = View {
            shown: size,
            blended: frames > 1,
            settled: true,
            ..*view
        };
        // The history begins anew with these frames.
        self.history = None;
        for _ in 1..frames {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            self.draw(gpu, &mut encoder, world, &view, size, None);
            gpu.queue.submit([encoder.finish()]);
            // Hundreds of frames would otherwise pile up.
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
        }
        let view = &view;
        let texture = image_texture(
            &gpu.device,
            "picture",
            size,
            self.output_format,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let target = texture.create_view(&Default::default());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.draw(gpu, &mut encoder, world, view, size, None);
        self.show(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("picture"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        }));
        gpu.queue.submit([encoder.finish()]);
        read_texture(gpu, &texture)
    }

    /// One small secondary camera, after submitting the main view. Keep the player's
    /// render targets and temporal history intact. The pixels arrive on a later frame.
    pub fn photograph(&mut self, gpu: &Gpu, world: World<'_>, camera: Camera, time: f32) -> std::sync::mpsc::Receiver<Vec<u8>> {
        let size = UVec2::splat(PHOTOGRAPH);
        let view = View { camera, sky_engine: true, time, shown: size, ..View::default() };
        let main = (self.image.take(), self.history.take(), self.lens.take());
        let (turns, company) = (std::mem::take(&mut self.turns), self.company.take());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.draw(gpu, &mut encoder, world, &view, size, None);
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let texture = image_texture(&gpu.device, "photograph", size, self.output_format, 1, usage);
        let target = texture.create_view(&Default::default());
        self.show(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("photograph"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target, depth_slice: None, resolve_target: None, ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        }));
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("photograph"),
            size: u64::from(size.element_product()) * 4,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(texture.as_image_copy(), wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { bytes_per_row: Some(size.x * 4), ..Default::default() },
        }, texture.size());
        let (send, receive) = std::sync::mpsc::channel();
        let bgra = self.output_format.remove_srgb_suffix() == wgpu::TextureFormat::Bgra8Unorm;
        let mapped = buffer.clone();
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
            if result.is_ok() && let Ok(bytes) = mapped.get_mapped_range(..) {
                let mut pixels = bytes.to_vec();
                if bgra {
                    pixels.chunks_exact_mut(4).for_each(|it| it.swap(0, 2));
                }
                let _ = send.send(pixels);
            }
        });
        gpu.queue.submit([encoder.finish()]);
        (self.image, self.history, self.lens) = main;
        // The shadow maps hold those of this picture now.
        (self.turns, self.company) = (turns.anew(), company);
        receive
    }

    /// The picture that [`Renderer::draw`] has made last, at another size: four bytes a pixel,
    /// red first.
    pub fn snapshot(&self, gpu: &Gpu, size: UVec2) -> Vec<u8> {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let texture = image_texture(&gpu.device, "snapshot", size, self.output_format, 1, usage);
        let target = texture.create_view(&Default::default());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        self.show(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("snapshot"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        }));
        gpu.queue.submit([encoder.finish()]);
        let mut pixels = read_texture(gpu, &texture);
        if self.output_format == wgpu::TextureFormat::Bgra8Unorm {
            pixels.chunks_exact_mut(4).for_each(|it| it.swap(0, 2));
        }
        pixels
    }

    fn new_image(&self, gpu: &Gpu, size: UVec2) -> Image {
        let device = &gpu.device;
        let on_chip =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
        let view = |label, format, samples, usage| {
            image_texture(device, label, size, format, samples, usage)
                .create_view(&Default::default())
        };
        let kept = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let depth = view("depth", DEPTH_FORMAT, SAMPLES, kept);
        let solid = view("solid scene", LIGHT_FORMAT, 1, kept);
        let bare = view("scene without the colour of the ground", LIGHT_FORMAT, 1, kept);
        Image {
            size,
            edges: view("edges", LIGHT_FORMAT, SAMPLES, on_chip),
            closest: self.water.nearest.of(gpu, [&solid, &bare], &depth, size),
            bare,
            solid,
            depth,
            light: view("light", LIGHT_FORMAT, 1, kept),
            surface: view("depth with water", DEPTH_FORMAT, 1, kept),
        }
    }
}

/// What output.wgsl reads besides the picture itself: the numbers of the frame and the eye, what bends the
/// light, how far away everything is, and the glow.
fn finishing<'a>(
    [frame, eye, bends]: [&'a wgpu::Buffer; 3],
    smooth: &'a wgpu::Sampler,
    image: &'a Image,
    halo: Option<&'a Halo>,
    effects: &'a wgpu::TextureView,
) -> Vec<(u32, wgpu::BindingResource<'a>)> {
    use wgpu::BindingResource::{Sampler, TextureView};
    // The editor needs only something to bind.
    let (glow, speeds) = halo.map_or((effects, effects), |it| (&it.view, &it.speeds));
    vec![
        (0, frame.as_entire_binding()),
        (2, Sampler(smooth)),
        (3, TextureView(&image.depth)),
        (4, TextureView(&image.surface)),
        (5, TextureView(glow)),
        (6, eye.as_entire_binding()),
        (7, TextureView(speeds)),
        (12, bends.as_entire_binding()),
    ]
}

/// The groups that show each of two pictures.
fn shows(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    pictures: &[wgpu::TextureView; 2],
    others: &[(u32, wgpu::BindingResource<'_>)],
) -> [wgpu::BindGroup; 2] {
    pictures.each_ref().map(|picture| {
        let all = std::iter::once((1, wgpu::BindingResource::TextureView(picture))).chain(others.iter().cloned());
        let entries: Vec<_> = all.map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }).collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("output"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        })
    })
}

/// The sources of shaders one after the other, as their files and what was built in.
fn joined(files: &[(&str, &str)]) -> String {
    let fresh = std::env::var_os("FRESH_SHADERS").is_some();
    let read = |&(path, built): &(&str, &str)| fresh.then(|| std::fs::read_to_string(path).ok()).flatten().unwrap_or(built.into());
    files.iter().map(read).collect()
}

/// How far it is from a place to the furthest corner of the world.
fn furthest(eye: Vec3, size: f32) -> f32 {
    (Vec2::new(eye.x, eye.z).abs() + 0.5 * size).length()
}

/// Where the walls around the world end: a little below its lowest point.
pub fn floor(heights: &HeightField) -> f32 {
    let (lowest, highest) = heights.range();
    lowest - 40.0 - 0.1 * (highest - lowest)
}

/// Everything in light.wgsl that surfaces need to be lit.
fn light_group(
    device: &wgpu::Device,
    uniform: impl Fn(u32, wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry,
    (sky, dome): (&Sky, &Dome),
    [shadows, lamp_shadows]: [&wgpu::Texture; 2],
    smooth: &wgpu::Sampler,
    ((club, air), lamps): (&(wgpu::Buffer, [wgpu::Texture; 2]), &wgpu::Buffer),
) -> (wgpu::BindGroupLayout, wgpu::BindGroup) {
    // Blades of grass are too thin to be lit anywhere but at their corners.
    let stage = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stage,
        ty,
        count: None,
    };
    // Cars look up in their corners how much of the sun reaches the road beside them.
    let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
    let for_corners = |it: wgpu::BindGroupLayoutEntry| wgpu::BindGroupLayoutEntry { visibility: both, ..it };
    let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("light"),
        entries: &[
            for_corners(entry(
                0,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            )),
            texture_entry(1, stage, true),
            texture_entry(2, stage, true),
            entry(
                3,
                texture(
                    wgpu::TextureSampleType::Float { filterable: true },
                    wgpu::TextureViewDimension::D3,
                ),
            ),
            uniform(4, both),
            for_corners(entry(
                5,
                texture(
                    wgpu::TextureSampleType::Depth,
                    wgpu::TextureViewDimension::D2Array,
                ),
            )),
            for_corners(entry(
                6,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
            )),
            texture_entry(7, both, true),
            entry(8, texture(wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D3)),
            entry(9, texture(wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D3)),
            uniform(10, stage),
            entry(11, texture(wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2Array)),
            entry(
                12,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            entry(
                13,
                texture(
                    wgpu::TextureSampleType::Depth,
                    wgpu::TextureViewDimension::D2Array,
                ),
            ),
        ],
    });
    let air = air.each_ref().map(|it| it.create_view(&Default::default()));
    let [shadow_view, lamp_view] = [shadows, lamp_shadows].map(|it| {
        it.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    });
    let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("shadows"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    });
    use wgpu::BindingResource::{Sampler, TextureView};
    let resources = [
        Sampler(smooth),
        TextureView(&sky.transmittance),
        TextureView(&sky.sky),
        TextureView(&sky.air),
        sky.light.as_entire_binding(),
        TextureView(&shadow_view),
        Sampler(&shadow_sampler),
        TextureView(&sky.clouds),
        TextureView(&air[0]),
        TextureView(&air[1]),
        club.as_entire_binding(),
        TextureView(&dome.view),
        lamps.as_entire_binding(),
        TextureView(&lamp_view),
    ];
    let entries: Vec<_> = resources
        .into_iter()
        .zip(0..)
        .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
        .collect();
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("light"),
        layout: &layout,
        entries: &entries,
    });
    (layout, group)
}

/// One of the maps of a texture that holds several.
fn layer_of(maps: &wgpu::Texture, layer: usize) -> wgpu::TextureView {
    maps.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_array_layer: layer as u32,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

fn resolved<'a>(
    view: &'a wgpu::TextureView,
    target: &'a wgpu::TextureView,
    clear: wgpu::Color,
) -> Option<wgpu::RenderPassColorAttachment<'a>> {
    Some(wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: Some(target),
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(clear),
            store: wgpu::StoreOp::Discard,
        },
    })
}

fn image_texture(
    device: &wgpu::Device,
    label: &str,
    size: UVec2,
    format: wgpu::TextureFormat,
    sample_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

/// A pipeline whose vertex shader, `cover`, fills the whole image. With
/// `behind_samples` it only fills what nothing else has covered.
fn full_image_pipeline(
    device: &wgpu::Device,
    source: String,
    fragment: &str,
    layout: Option<&wgpu::PipelineLayout>,
    format: wgpu::TextureFormat,
    behind_samples: Option<u32>,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(fragment),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(fragment),
        layout,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("cover"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: behind_samples.map(|_| wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: behind_samples.unwrap_or(1),
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(fragment),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Matches `Blend` in history.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BlendUniforms {
    before: Mat4,
    back: Mat4,
    shake: Vec2,
    fresh: f32,
    first: f32,
    still: f32,
    _pad: f32,
    effects: f32,
    animated: f32,
    /// The line that leaves swing along.
    swings: Vec4,
    moving: Moving,
}

/// Points spread evenly over a square, one after the other (Halton, 1964).
fn halton(index: u32, base: u32) -> f32 {
    let (mut index, mut fraction, mut result) = (index, 1.0, 0.0);
    while index > 0 {
        fraction /= base as f32;
        result += fraction * (index % base) as f32;
        index /= base;
    }
    result
}
