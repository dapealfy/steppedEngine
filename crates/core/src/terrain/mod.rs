//! Builds terrain from layers on the GPU.

mod atlas;
mod erosion;
mod field;
mod passes;
mod steps;

use std::ops::Range;
use std::sync::{Arc, mpsc};

use wgpu::util::DeviceExt;

use crate::{Area, Gpu, Layer, Network, PackedPiece, Picture, Raster, Scene};
use erosion::Erosion;
use passes::{LayerViews, Parameters, Part, Pass, Passes};
use steps::{Step, repainted, steps};

pub use atlas::Atlas;
pub use erosion::{FACTOR as EROSION_FACTOR, MAP_FORMAT as EROSION_FORMAT};
pub use field::{HeightField, Origin};
pub use passes::PIECES;

/// Uniform buffers are read at offsets that are multiples of this.
const STRIDE: usize = 256;
/// Level ground first, then at most two passes for each layer, then the roads.
const MAX_STEPS: usize = 2 + 2 * Scene::MAX_LAYERS;
/// Samples a side of the largest part that is rebuilt on its own.
const PART: u32 = 1280;
/// How far around a place the sky it sees is measured, in metres. See surface.wgsl.
const HORIZON: f32 = 172.0;

/// The maps that describe a terrain, and what it takes to build them.
pub struct Terrain {
    size: f32,
    resolution: u32,
    /// What the maps show, once nothing is left to do.
    built: Vec<Step>,
    /// Steps of a terrain under construction that have not run yet.
    to_do: Range<usize>,
    /// The roads that the ground has to meet.
    roads: Arc<Network>,
    laid: Option<Laid>,
    /// Where the sea is, for erosion.
    sea: Option<f32>,
    erosion: Erosion,
    passes: Passes,
    atlas: Atlas,
    /// Heightmap pictures in use.
    pictures: Vec<(Arc<Picture>, wgpu::TextureView)>,
    parameters: wgpu::Buffer,
    parts: wgpu::Buffer,
    /// The same texture as the first version in `work`.
    heights: wgpu::Texture,
    work: Work,
    /// Where parts are built, so that the rest of the terrain stays intact.
    bench: Option<Work>,
    surface: wgpu::Texture,
    /// For each mip level of the surface map, its pass.
    surface_groups: Vec<wgpu::BindGroup>,
    /// A copy of the heights for the processor.
    field: HeightField,
    /// Where newer heights have not been copied yet.
    outdated: Option<Area>,
    copying: Option<Copying>,
}

/// Where layers are put on top of each other. Each one reads one version of the
/// heights and writes the other, and the last one always writes the first.
struct Work {
    side: u32,
    versions: [wgpu::Texture; 2],
    /// Between the two passes of a blur. Most terrains never need it.
    halfway: Option<wgpu::Texture>,
}

/// Roads on the GPU.
struct Laid {
    network: Arc<Network>,
    pieces: wgpu::Buffer,
    tiles: wgpu::Buffer,
    falls: wgpu::Buffer,
}

/// Heights on their way back from the GPU.
struct Copying {
    area: Area,
    /// Bytes from one row to the next.
    row: u32,
    buffer: wgpu::Buffer,
    done: mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
}

impl Terrain {
    pub const HEIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
    pub const SURFACE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

    /// Maps for a square world. `resolution` is the number of samples a side,
    /// one more than a power of two.
    pub fn new(gpu: &Gpu, size: f32, resolution: u32) -> Self {
        let device = &gpu.device;
        let passes = Passes::new(device);
        let work = Work::new(device, resolution);
        let heights = work.versions[0].clone();
        let surface = map(
            device,
            "surface",
            resolution,
            resolution.ilog2() + 1,
            Self::SURFACE_FORMAT,
        );
        let uniforms = |label, count: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (count * STRIDE) as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let parts = uniforms("parts of the surface", surface.mip_level_count() as usize);
        let heights_view = heights.create_view(&Default::default());
        Self {
            size,
            resolution,
            built: Vec::new(),
            to_do: 0..0,
            roads: Arc::default(),
            laid: None,
            sea: None,
            erosion: Erosion::new(gpu, size, resolution),
            atlas: Atlas::new(gpu),
            pictures: Vec::new(),
            parameters: uniforms("layer parameters", MAX_STEPS),
            surface_groups: passes.surface_groups(gpu, &heights_view, &surface, &parts),
            parts,
            passes,
            heights,
            work,
            bench: None,
            surface,
            field: HeightField::level(size, resolution as usize),
            outdated: None,
            copying: None,
        }
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    /// Metres between samples.
    pub fn spacing(&self) -> f32 {
        self.size / (self.resolution - 1) as f32
    }

    /// Height in metres at every sample.
    pub fn height_map(&self) -> &wgpu::Texture {
        &self.heights
    }

    /// Rise per metre to the east and to the south, curvature, and how open
    /// the sky is. It has mip levels.
    pub fn surface_map(&self) -> &wgpu::Texture {
        &self.surface
    }

    /// Chooses the roads that the ground comes to meet. The maps follow when the
    /// terrain is built the next time.
    pub fn lay(&mut self, roads: &Arc<Network>) {
        // Two networks from the same roads are the same.
        if !Arc::ptr_eq(&self.roads, roads) && self.roads != *roads {
            self.roads = roads.clone();
        }
    }

    /// Tells erosion where the sea is. The maps follow when the terrain is
    /// built the next time.
    pub fn flood(&mut self, sea: Option<f32>) {
        self.sea = sea;
    }

    /// What erosion leaves behind: how much water runs at each place from 0 to
    /// 1, and how many metres of ground it took away and left there. It has
    /// [`EROSION_FACTOR`] times fewer samples a side than the heights, and mip
    /// levels. It holds zeros without erosion.
    pub fn erosion_maps(&self) -> &wgpu::Texture {
        self.erosion.maps()
    }

    /// How far the erosion that the terrain waits for has got, from 0 to 1.
    pub fn eroding(&self) -> Option<f32> {
        let index = self.to_do.start;
        if self.to_do.is_empty() || self.built[index].pass != Pass::Erode {
            return None;
        }
        let done = self.erosion.eroded(&self.built, index).is_some();
        Some(if done {
            1.0
        } else {
            self.erosion.progress().unwrap_or(0.0)
        })
    }

    /// Whether the maps are up to date with these layers.
    pub fn shows(&self, layers: &[Layer]) -> bool {
        self.to_do.is_empty() && self.steps(layers) == self.built
    }

    /// Brings the maps up to date with the layers. Returns false if they already were.
    pub fn build(&mut self, gpu: &Gpu, layers: &[Layer]) -> bool {
        self.build_some(gpu, layers, usize::MAX)
    }

    /// Does at most `count` steps of [`Terrain::build`], about one for each
    /// layer. While [`Terrain::shows`] is false the maps hold nothing useful.
    /// Returns false if there was nothing to do.
    pub fn build_some(&mut self, gpu: &Gpu, layers: &[Layer], count: usize) -> bool {
        if self.shows(layers) {
            return false;
        }
        if self.touch_up(gpu, layers) {
            return true;
        }
        let wanted = self.steps(layers);
        if wanted != self.built {
            self.start(gpu, wanted);
        }

        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let whole = [self.resolution; 2];
        let mut budget = count;
        while budget > 0 && !self.to_do.is_empty() {
            let index = self.to_do.start;
            // Erosion is worked out in chunks before its step can run.
            if self.built[index].pass == Pass::Erode
                && self.erosion.eroded(&self.built, index).is_none()
            {
                let (source, _) = versions(&self.built, index);
                let below = self.work.versions[source].create_view(&Default::default());
                let finished = self
                    .erosion
                    .work(gpu, &mut encoder, &self.built, index, &below);
                budget -= 1;
                // Long work is handed over in parts, so that no command buffer
                // grows too long.
                gpu.queue.submit([encoder.finish()]);
                encoder = gpu.device.create_command_encoder(&Default::default());
                if !finished || budget == 0 {
                    continue;
                }
            }
            self.run(gpu, &mut encoder, &self.built, index..index + 1, &self.work, whole);
            self.to_do.start += 1;
            budget -= 1;
        }
        if self.to_do.is_empty() {
            self.measure(gpu, &mut encoder, self.everything());
            let heights = self.heights.create_view(&Default::default());
            self.erosion
                .gather(gpu, &mut encoder, &self.built, &heights);
            self.outdated = Some(self.everything());
        }
        gpu.queue.submit([encoder.finish()]);
        true
    }

    /// If nothing but painted ground is different, brings that part of the maps
    /// up to date at once. Returns whether they show these layers now.
    pub fn touch_up(&mut self, gpu: &Gpu, layers: &[Layer]) -> bool {
        if !self.to_do.is_empty() {
            return false;
        }
        let wanted = self.steps(layers);
        if wanted == self.built {
            return true;
        }
        let Some(areas) = repainted(&self.built, &wanted) else {
            return false;
        };
        if let Some(area) = areas.into_iter().reduce(Area::join)
            && !self.build_part(gpu, &wanted, area)
        {
            return false;
        }
        self.built = wanted;
        true
    }

    fn steps(&self, layers: &[Layer]) -> Vec<Step> {
        steps(layers, &self.roads, self.sea, self.size, self.resolution)
    }

    fn everything(&self) -> Area {
        Area {
            low: [0; 2],
            high: [self.resolution as usize; 2],
        }
    }

    /// Prepares to build something new, whatever was under way before.
    fn start(&mut self, gpu: &Gpu, steps: Vec<Step>) {
        self.work.prepare(&gpu.device, &steps);
        self.erosion.keep(&steps);
        self.upload(gpu, &steps, self.everything());
        self.to_do = 0..steps.len();
        self.built = steps;
        // The maps are about to hold half-built ground, which nobody should copy.
        self.outdated = None;
    }

    /// Sends everything that the steps need to know about a part of the terrain.
    fn upload(&mut self, gpu: &Gpu, steps: &[Step], part: Area) {
        let maps: Vec<&Raster> = steps
            .iter()
            .flat_map(|step| [&step.own_map, &step.painted_mask])
            .filter_map(Option::as_deref)
            .collect();
        self.atlas.hold(gpu, &maps);

        let pictures = || steps.iter().filter_map(|step| step.picture.as_ref());
        self.pictures
            .retain(|(held, _)| pictures().any(|picture| Arc::ptr_eq(picture, held)));
        for picture in pictures() {
            if self.picture(picture).is_none() {
                let view = picture_view(gpu, picture);
                self.pictures.push((picture.clone(), view));
            }
        }

        let roads = steps.iter().find_map(|step| step.roads.as_ref());
        self.laid
            .take_if(|laid| roads.is_none_or(|it| !Arc::ptr_eq(it, &laid.network)));
        if let Some(network) = roads
            && self.laid.is_none()
        {
            let list = |label, contents: &[u8]| {
                // A list can't be empty.
                let mut contents = contents.to_vec();
                contents.resize(contents.len().max(size_of::<PackedPiece>()), 0);
                gpu.device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some(label),
                        contents: &contents,
                        usage: wgpu::BufferUsages::STORAGE,
                    })
            };
            self.laid = Some(Laid {
                network: network.clone(),
                pieces: list("roads", bytemuck::cast_slice(&network.pieces)),
                tiles: list("where roads are", bytemuck::cast_slice(&network.wide.words)),
                falls: list("waterfalls", bytemuck::cast_slice(&network.falls)),
            });
        }

        let mut bytes = vec![0; steps.len() * STRIDE];
        for (step, slot) in steps.iter().zip(bytes.chunks_mut(STRIDE)) {
            let parameters = Parameters {
                origin: part.low.map(|at| at as u32),
                extent: part.size().map(|size| size as u32),
                ..step.parameters
            };
            slot[..size_of::<Parameters>()].copy_from_slice(bytemuck::bytes_of(&parameters));
        }
        gpu.queue.write_buffer(&self.parameters, 0, &bytes);
    }

    fn picture(&self, picture: &Arc<Picture>) -> Option<&wgpu::TextureView> {
        let mut pictures = self.pictures.iter();
        let found = pictures.find(|(held, _)| Arc::ptr_eq(picture, held));
        found.map(|(_, view)| view)
    }

    /// Runs some of the steps that were uploaded last, for `extent` samples.
    fn run(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        steps: &[Step],
        range: Range<usize>,
        work: &Work,
        extent: [u32; 2],
    ) {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("build terrain"),
            timestamp_writes: None,
        });
        let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        let pages = self.atlas.view();
        let blank = picture_view(gpu, &Picture::default());
        for index in range {
            let step = &steps[index];
            let (source, target) = versions(steps, index);
            let below = view(&work.versions[source]);
            let above = view(&work.versions[target]);
            let halfway = work.halfway.as_ref().map(view);
            // Nothing can be read and written at once, so `halfway` only shows
            // up where it is needed.
            let (between, result) = match (step.pass, &halfway) {
                (Pass::SmoothAcross, Some(halfway)) => (&below, halfway),
                (Pass::SmoothDown, Some(halfway)) => (halfway, &above),
                _ => (&below, &above),
            };
            let groups = extent.map(|side| side.div_ceil(8));
            pass.set_pipeline(self.passes.pipeline(step.pass));
            if step.pass == Pass::Roads {
                let laid = self
                    .laid
                    .as_ref()
                    .expect("roads are uploaded with their step");
                let group = self.passes.road_group(
                    gpu,
                    &self.parameters,
                    [&below, &above],
                    [&laid.pieces, &laid.tiles, &laid.falls],
                );
                pass.set_bind_group(0, &group, &[(index * STRIDE) as u32]);
                pass.dispatch_workgroups(groups[0], groups[1], 1);
                continue;
            }
            let picture = step.picture.as_ref().and_then(|held| self.picture(held));
            let group = self.passes.layer_group(
                gpu,
                &self.parameters,
                &LayerViews {
                    below: &below,
                    halfway: between,
                    result,
                    pages: &pages,
                    own_map: &self.atlas.index(gpu, step.own_map.as_deref()),
                    painted_mask: &self.atlas.index(gpu, step.painted_mask.as_deref()),
                    picture: picture.unwrap_or(&blank),
                },
            );
            pass.set_bind_group(0, &group, &[(index * STRIDE) as u32]);
            if step.pass == Pass::Erode {
                let eroded = self
                    .erosion
                    .eroded(steps, index)
                    .expect("erosion is worked out before its step runs");
                let extra =
                    self.passes
                        .eroded_group(gpu, &view(&eroded.result), &view(&eroded.applied));
                pass.set_bind_group(1, &extra, &[]);
                pass.dispatch_workgroups(groups[0], groups[1], 1);
                // Only the whole terrain shows how much of the erosion applies.
                if extent == [self.resolution; 2] {
                    let side = eroded.applied.width().div_ceil(8);
                    pass.set_pipeline(&self.passes.erosion_mask);
                    pass.dispatch_workgroups(side, side, 1);
                }
                continue;
            }
            pass.dispatch_workgroups(groups[0], groups[1], 1);
        }
    }

    /// Brings the surface map up to date where the heights have changed.
    fn measure(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, changed: Area) {
        let margin = (HORIZON / self.spacing()).ceil() as usize;
        let area = changed.grow(margin, self.resolution as usize);
        // Each mip level covers the same ground with half the samples.
        let areas: Vec<Area> = (0..self.surface_groups.len())
            .map(|level| {
                let side = (self.resolution as usize >> level).max(1);
                Area {
                    low: area.low.map(|at| (at >> level).min(side - 1)),
                    high: area.high.map(|at| ((at >> level) + 1).min(side)),
                }
            })
            .collect();
        let mut bytes = vec![0; areas.len() * STRIDE];
        for (area, slot) in areas.iter().zip(bytes.chunks_mut(STRIDE)) {
            let part = Part {
                spacing: self.spacing(),
                _pad: 0,
                origin: area.low.map(|at| at as u32),
            };
            slot[..size_of::<Part>()].copy_from_slice(bytemuck::bytes_of(&part));
        }
        gpu.queue.write_buffer(&self.parts, 0, &bytes);

        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("measure terrain"),
            timestamp_writes: None,
        });
        for (level, (group, area)) in self.surface_groups.iter().zip(&areas).enumerate() {
            let pipeline = if level == 0 {
                &self.passes.measure
            } else {
                &self.passes.shrink
            };
            let groups = area.size().map(|size| size.div_ceil(8) as u32);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[(level * STRIDE) as u32]);
            pass.dispatch_workgroups(groups[0], groups[1], 1);
        }
    }

    /// Rebuilds the part of the terrain that follows from a change in an area.
    /// Returns false if that part is too large to be worth it.
    fn build_part(&mut self, gpu: &Gpu, steps: &[Step], changed: Area) -> bool {
        let side = self.resolution as usize;
        let spacing = self.spacing();
        let margin = steps
            .iter()
            .filter(|step| step.margin > 0.0)
            .map(|step| (step.margin / spacing).ceil() as usize + 1)
            .sum();
        // A change spreads as far as the steps look around, and to know a
        // place they need to see that much around it.
        let result = changed.grow(margin, side);
        let needed = result.grow(margin, side);
        if needed.size().into_iter().max() > Some(PART as usize) {
            return false;
        }
        let mut bench = self
            .bench
            .take()
            .unwrap_or_else(|| Work::new(&gpu.device, PART.min(self.resolution)));
        bench.prepare(&gpu.device, steps);
        self.upload(gpu, steps, needed);

        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let extent = needed.size().map(|size| size as u32);
        self.run(gpu, &mut encoder, steps, 0..steps.len(), &bench, extent);
        let origin = |[x, y]: [usize; 2]| wgpu::Origin3d {
            x: x as u32,
            y: y as u32,
            z: 0,
        };
        let [width, height] = result.size();
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                origin: origin([0, 1].map(|axis| result.low[axis] - needed.low[axis])),
                ..bench.versions[0].as_image_copy()
            },
            wgpu::TexelCopyTextureInfo {
                origin: origin(result.low),
                ..self.heights.as_image_copy()
            },
            wgpu::Extent3d {
                width: width as u32,
                height: height as u32,
                depth_or_array_layers: 1,
            },
        );
        self.measure(gpu, &mut encoder, result);
        let heights = self.heights.create_view(&Default::default());
        self.erosion.gather(gpu, &mut encoder, steps, &heights);
        gpu.queue.submit([encoder.finish()]);
        self.bench = Some(bench);
        self.outdated = Some(self.outdated.map_or(result, |area| area.join(result)));
        true
    }

    /// The heights as the processor knows them. They follow the maps a frame or
    /// two behind, as [`Terrain::take_heights`] brings them in.
    pub fn heights(&self) -> &HeightField {
        &self.field
    }

    /// Levels the ground for buildings: `to` is the ground that [`Terrain::heights`] shows, with other heights at
    /// some samples. The maps follow at once. Returns whether anything has changed.
    pub fn level(&mut self, gpu: &Gpu, to: &HeightField) -> bool {
        if self.heights_pending() || self.field.origin() != to.origin() || self.field.is(to) {
            return false;
        }
        const TILE: usize = 64;
        let side = self.resolution as usize;
        let across = side.div_ceil(TILE);
        let tile_of = |at: u32| (at as usize / side / TILE) * across + at as usize % side / TILE;
        let mut tiles: Vec<usize> = self.field.changed().chain(to.changed()).map(tile_of).collect();
        tiles.sort_unstable();
        tiles.dedup();
        let areas = tiles.into_iter().map(|tile| {
            let low = [tile % across * TILE, tile / across * TILE];
            Area { low, high: low.map(|at| (at + TILE).min(side)) }
        });
        let mut changed: Option<Area> = None;
        for area in areas {
            let [width, height] = area.size();
            let rows = (area.low[1]..area.high[1]).flat_map(|z| &to.heights()[z * side + area.low[0]..][..width]);
            let heights: Vec<f32> = rows.copied().collect();
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x: area.low[0] as u32, y: area.low[1] as u32, z: 0 },
                    ..self.heights.as_image_copy()
                },
                bytemuck::cast_slice(&heights),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((width * size_of::<f32>()) as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 },
            );
            changed = Some(changed.map_or(area, |it| it.join(area)));
        }
        if let Some(area) = changed {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            self.measure(gpu, &mut encoder, area);
            gpu.queue.submit([encoder.finish()]);
        }
        self.field = to.clone();
        true
    }

    /// Whether newer heights are on their way.
    pub fn heights_pending(&self) -> bool {
        self.outdated.is_some() || self.copying.is_some()
    }

    /// Takes in the heights that have come back from the GPU and sends for newer
    /// ones. Returns whether any came. Call it every frame.
    pub fn take_heights(&mut self, gpu: &Gpu) -> bool {
        // A lost device is reported by the calls that draw.
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        let mut came = false;
        if let Some(copying) = self.copying.take() {
            match copying.done.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    self.copying = Some(copying);
                    return false;
                }
                Ok(Ok(())) => {
                    if let Ok(bytes) = copying.buffer.get_mapped_range(..) {
                        self.field
                            .replace(copying.area, &bytes, copying.row as usize);
                        came = true;
                    }
                }
                Ok(Err(_)) | Err(mpsc::TryRecvError::Disconnected) => {}
            }
        }
        if let Some(area) = self.outdated.take() {
            self.copying = Some(self.copy(gpu, area));
        }
        came
    }

    /// Waits until the heights of everything built so far have come back.
    pub fn heights_now(&mut self, gpu: &Gpu) -> &HeightField {
        while self.heights_pending() {
            self.take_heights(gpu);
            if self.copying.is_some() {
                gpu.device
                    .poll(wgpu::PollType::wait_indefinitely())
                    .expect("the GPU finishes the copy");
            }
        }
        &self.field
    }

    fn copy(&self, gpu: &Gpu, area: Area) -> Copying {
        let [width, height] = area.size().map(|size| size as u32);
        let row =
            (width * size_of::<f32>() as u32).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("heights for the processor"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: area.low[0] as u32,
                    y: area.low[1] as u32,
                    z: 0,
                },
                ..self.heights.as_image_copy()
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let (sender, done) = mpsc::channel();
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
            // The receiver is gone if the terrain was dropped meanwhile.
            let _ = sender.send(result);
        });
        gpu.queue.submit([encoder.finish()]);
        Copying {
            area,
            row,
            buffer,
            done,
        }
    }
}

/// Which version of the heights a step reads, and which it writes.
fn versions(steps: &[Step], index: usize) -> (usize, usize) {
    // Counted from the end, so that the last step writes the first version.
    let writes = |step: &&Step| step.pass != Pass::SmoothAcross;
    let target = steps[index + 1..].iter().filter(writes).count() % 2;
    // The other half of a blur writes next, and reads what this one reads.
    if steps[index].pass == Pass::SmoothAcross {
        (target, target)
    } else {
        (1 - target, target)
    }
}

impl Work {
    fn new(device: &wgpu::Device, side: u32) -> Self {
        let version = |label| map(device, label, side, 1, Terrain::HEIGHT_FORMAT);
        Self {
            side,
            versions: [version("heights"), version("heights, other")],
            halfway: None,
        }
    }

    /// Makes sure there is everything that the steps write to.
    fn prepare(&mut self, device: &wgpu::Device, steps: &[Step]) {
        if steps.iter().any(|step| step.pass == Pass::SmoothAcross) {
            self.halfway.get_or_insert_with(|| {
                let label = "halfway through a blur";
                map(device, label, self.side, 1, Terrain::HEIGHT_FORMAT)
            });
        }
    }
}

/// A square map that passes can write and everything else can read.
fn map(
    device: &wgpu::Device,
    label: &str,
    side: u32,
    mip_level_count: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn picture_view(gpu: &Gpu, picture: &Picture) -> wgpu::TextureView {
    let texture = gpu.device.create_texture_with_data(
        &gpu.queue,
        &wgpu::TextureDescriptor {
            label: Some("heightmap picture"),
            size: wgpu::Extent3d {
                width: picture.width as u32,
                height: picture.height as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        Default::default(),
        bytemuck::cast_slice(&picture.values),
    );
    texture.create_view(&Default::default())
}
