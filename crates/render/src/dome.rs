//! Clouds with volume, for Play: one picture of the whole sky, worked out a few rows in
//! each frame. See dome.wgsl.

use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec4, vec3};
use studio_core::{Gpu, wind};

/// Texels a side. A multiple of [`BAND`].
const SIDE: u32 = 1536;
/// How often it gets half as large, for rough mirrors.
const LEVELS: u32 = 7;
/// So many rows are filled in each frame.
const BAND: u32 = 16;
/// Texels along each side of the noise that clouds bulge with.
const BULGES: u32 = 96;
/// Seconds that a finished picture takes to replace the one before.
const FADE: f32 = 1.4;
/// Metres that clouds drift in a second.
const DRIFT: Vec3 = vec3(wind::ALOFT * wind::TRADE.x, 0.0, wind::ALOFT * wind::TRADE.y);

/// Matches `Taking` in dome.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Taking {
    eye: Vec3,
    late: f32,
    sun: Vec3,
    cover: f32,
    row: u32,
    time: f32,
    _pad: [f32; 2],
}

/// What a picture was, or has to be, taken of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    pub eye: Vec3,
    pub time: f32,
    /// Points at the sun or the moon.
    pub sun: Vec3,
    /// That has no light to speak of, so nobody sees from where it would come.
    pub faint: bool,
    pub cover: f32,
}

impl Moment {
    /// Whether a picture of this one still does for another, until the next one takes its
    /// place. Clouds may gather or thin out meanwhile, and the light may come from somewhere
    /// else if it has crept there bit by bit: how bright and which colour it is does not wait
    /// for the next picture, only which side of a cloud it falls on.
    fn resembles(&self, now: &Self, crept: bool) -> bool {
        self.eye.distance(now.eye) < 900.0
            && (0.0..40.0).contains(&(now.time - self.time))
            && (now.faint || crept || self.sun.dot(now.sun) > 0.9995)
    }

    /// From where it shows the clouds where they are now.
    fn seen_from(&self, now: &Self) -> Vec3 {
        self.eye + DRIFT * (now.time - self.time)
    }
}

pub struct Dome {
    /// Both pictures, with all their sizes.
    pub view: wgpu::TextureView,
    taking: wgpu::Buffer,
    fill: wgpu::ComputePipeline,
    blur: wgpu::ComputePipeline,
    /// One for each of the two pictures.
    fills: [wgpu::BindGroup; 2],
    blurs: [Vec<wgpu::BindGroup>; 2],
    plan: Plan,
    /// What the next pass has to do.
    work: Option<Work>,
}

/// Rows of a picture that a frame fills.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Work {
    picture: usize,
    of: Moment,
    row: u32,
    rows: u32,
}

/// Which picture is shown, and how far the next one is.
#[derive(Default)]
struct Plan {
    taken: [Option<Moment>; 2],
    /// The one that is shown, or gives way to the other one.
    shown: usize,
    /// How much of the other one is shown already.
    fresh: f32,
    /// Rows of the other one that are filled.
    rows: u32,
    time: f32,
    /// Where the light came from in the frame before.
    sun: Vec3,
}

impl Plan {
    /// What a frame has to work out. `at_once` is for pictures that stand on their own.
    fn next(&mut self, now: Moment, at_once: bool) -> Option<Work> {
        let passed = (now.time - self.time).max(0.0);
        let crept = self.sun.dot(now.sun) > 0.9998;
        (self.time, self.sun) = (now.time, now.sun);
        let still_good = self.taken[self.shown].is_some_and(|it| if at_once { it == now } else { it.resembles(&now, crept) });
        if !still_good {
            // The first one, or somewhere else, or a picture that has to be exact.
            self.taken[self.shown] = Some(now);
            (self.fresh, self.rows) = (0.0, 0);
            return Some(Work { picture: self.shown, of: now, row: 0, rows: SIDE });
        }
        if at_once {
            self.fresh = 0.0;
            return None;
        }
        if self.rows >= SIDE {
            self.fresh += passed / FADE;
            if self.fresh >= 1.0 {
                self.shown = 1 - self.shown;
                (self.fresh, self.rows) = (0.0, 0);
            }
            return None;
        }
        let picture = 1 - self.shown;
        if self.rows == 0 {
            self.taken[picture] = Some(now);
        }
        let of = self.taken[picture].unwrap_or(now);
        self.rows += BAND;
        Some(Work { picture, of, row: self.rows - BAND, rows: BAND })
    }

    /// For each picture the place from which it looks like the sky does now, and how much
    /// of it to show.
    fn domes(&self, now: Moment) -> [Vec4; 2] {
        let mut domes = [Vec4::ZERO; 2];
        let share = self.fresh * self.fresh * (3.0 - 2.0 * self.fresh);
        for (index, share) in [(self.shown, 1.0 - share), (1 - self.shown, share)] {
            if let (Some(taken), true) = (self.taken[index], share > 0.0) {
                domes[index] = taken.seen_from(&now).extend(share);
            }
        }
        domes
    }
}

impl Dome {
    /// `weather` is the map that says where the clouds are.
    pub fn new(gpu: &Gpu, weather: &wgpu::TextureView, smooth: &wgpu::Sampler) -> Self {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("clouds"),
            source: wgpu::ShaderSource::Wgsl(wgsl!("shaders/frame.wgsl", "shaders/wind.wgsl", "shaders/clouds.wgsl", "shaders/dome.wgsl").into()),
        });
        let pipeline = |entry| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let texture = |label, size, levels, dimension| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: levels,
                sample_count: 1,
                dimension,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let cube = wgpu::Extent3d { width: BULGES, height: BULGES, depth_or_array_layers: BULGES };
        let bulges = texture("bulges of clouds", cube, 1, wgpu::TextureDimension::D3).create_view(&Default::default());
        let both = wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 2 };
        let domes = texture("clouds", both, LEVELS, wgpu::TextureDimension::D2);
        let level = |layer: usize, level| {
            domes.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: layer as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        };
        let sampler = |label, wrap| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                address_mode_u: wrap,
                address_mode_v: wrap,
                address_mode_w: wrap,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            })
        };
        // Far away the weather is a mirror image of that above the island.
        let mirrored = sampler("weather", wgpu::AddressMode::MirrorRepeat);
        let repeated = sampler("bulges of clouds", wgpu::AddressMode::Repeat);
        let taking = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("clouds"),
            size: size_of::<Taking>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        use wgpu::BindingResource::{Sampler, TextureView};
        let group = |pipeline: &wgpu::ComputePipeline, bindings: &[(u32, wgpu::BindingResource<'_>)]| {
            let entries: Vec<_> = (bindings.iter())
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding: *binding, resource: resource.clone() })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("clouds"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        };
        let bulging = pipeline("fill_bulges");
        let made = group(&bulging, &[(7, TextureView(&bulges))]);
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&bulging);
            pass.set_bind_group(0, &made, &[]);
            pass.dispatch_workgroups(BULGES / 4, BULGES / 4, BULGES / 4);
        }
        gpu.queue.submit([encoder.finish()]);

        let (fill, blur) = (pipeline("fill_dome"), pipeline("blur_dome"));
        Self {
            fills: [0, 1].map(|layer| {
                let bindings = [
                    (1, taking.as_entire_binding()),
                    (2, TextureView(weather)),
                    (3, Sampler(&mirrored)),
                    (4, TextureView(&bulges)),
                    (5, Sampler(&repeated)),
                    (6, TextureView(&level(layer, 0))),
                ];
                group(&fill, &bindings)
            }),
            blurs: [0, 1].map(|layer| {
                (1..LEVELS)
                    .map(|size| {
                        let (from, to) = (level(layer, size - 1), level(layer, size));
                        group(&blur, &[(6, TextureView(&to)), (8, TextureView(&from)), (9, Sampler(smooth))])
                    })
                    .collect()
            }),
            view: domes.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            taking,
            fill,
            blur,
            plan: Plan::default(),
            work: None,
        }
    }

    /// Decides what to work out in this frame. Returns for each picture the place from
    /// which it looks like the sky does now, and how much of it to show. `at_once` is for
    /// pictures that stand on their own.
    pub fn plan(&mut self, gpu: &Gpu, now: Moment, at_once: bool) -> [Vec4; 2] {
        self.work = self.plan.next(now, at_once);
        if let Some(Work { of, row, .. }) = self.work {
            let taking = Taking {
                eye: of.eye,
                late: now.time - of.time,
                sun: of.sun,
                cover: of.cover,
                row,
                time: of.time,
                _pad: [0.0; 2],
            };
            gpu.queue.write_buffer(&self.taking, 0, bytemuck::bytes_of(&taking));
        }
        self.plan.domes(now)
    }

    /// Does what was planned. The map of the weather has to be up to date.
    pub fn update(&self, pass: &mut wgpu::ComputePass<'_>) {
        let Some(Work { picture, row, rows, .. }) = self.work else { return };
        pass.set_pipeline(&self.fill);
        pass.set_bind_group(0, &self.fills[picture], &[]);
        pass.dispatch_workgroups(SIDE / 8, rows / 8, 1);
        if row + rows >= SIDE {
            pass.set_pipeline(&self.blur);
            for (group, size) in self.blurs[picture].iter().zip(1..) {
                pass.set_bind_group(0, group, &[]);
                pass.dispatch_workgroups((SIDE >> size).div_ceil(8), (SIDE >> size).div_ceil(8), 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EACH: f32 = 1.0 / 30.0;

    /// On a road at 100 km/h, while clouds gather.
    fn at(seconds: f32) -> Moment {
        let sun = vec3(0.3, 0.6, 0.2).normalize();
        Moment { eye: vec3(28.0 * seconds, 5.0, 0.0), time: seconds, sun, faint: false, cover: (0.4 + 0.1 * seconds).min(1.0) }
    }

    #[test]
    fn pictures_of_the_sky_are_finished_before_they_fade_in() {
        let mut plan = Plan::default();
        let mut filled = [0; 2];
        let mut shares = [1.0, 0.0];
        let mut changes = 0;
        for frame in 0..1800 {
            let now = at(frame as f32 * EACH);
            let shown = plan.shown;
            if let Some(work) = plan.next(now, false) {
                assert_eq!(work.rows, if frame == 0 { SIDE } else { BAND }, "only the first is made at once");
                assert_eq!(work.row, if work.row == 0 { 0 } else { filled[work.picture] }, "row after row");
                assert_eq!(plan.domes(now)[work.picture].w, if frame == 0 { 1.0 } else { 0.0 }, "nobody sees it yet");
                filled[work.picture] = work.row + work.rows;
            }
            changes += usize::from(plan.shown != shown);
            let domes = plan.domes(now).map(|it| it.w);
            assert!((domes[0] + domes[1] - 1.0).abs() < 1e-5);
            for index in 0..2 {
                assert!(domes[index] == 0.0 || filled[index] >= SIDE, "{frame}: a picture shows that is not finished");
                assert!((domes[index] - shares[index]).abs() < 0.05, "{frame}: the sky jumps");
            }
            shares = domes;
        }
        assert!(changes > 8, "a new picture every few seconds, not {changes} in a minute");
    }

    #[test]
    fn a_sun_that_creeps_on_makes_no_frame_slow() {
        let mut plan = Plan::default();
        let height = |frame: i32| 0.5 - 0.004 * frame as f32;
        let setting = |frame: i32| Moment { sun: vec3(1.0, height(frame), 0.0).normalize(), ..at(frame as f32 * EACH) };
        plan.next(setting(0), false);
        for frame in 1..200 {
            assert!(plan.next(setting(frame), false).is_none_or(|it| it.rows == BAND), "at {frame}");
        }
        // Then comes the moon, before one could tell.
        let moon = Moment { sun: vec3(-0.9, 0.3, 0.2).normalize(), faint: true, ..setting(200) };
        assert!(plan.next(moon, false).is_none_or(|it| it.rows == BAND));
        assert!(plan.next(setting(201), false).is_some_and(|it| it.rows == SIDE), "a cut to another hour");
    }

    #[test]
    fn another_place_gets_its_own_sky_at_once() {
        let mut plan = Plan::default();
        plan.next(at(0.0), false);
        let there = Moment { eye: vec3(5000.0, 3.0, 0.0), ..at(EACH) };
        let work = plan.next(there, false).expect("a new picture");
        assert_eq!((work.row, work.rows, work.of), (0, SIDE, there));
        assert_eq!(plan.domes(there)[work.picture], there.eye.extend(1.0));
        // A picture that stands on its own is exact, and only made once.
        assert!(plan.next(at(9.0), true).is_some_and(|it| it.rows == SIDE));
        assert!(plan.next(at(9.0), true).is_none());
        assert!(plan.next(at(9.1), true).is_some());
    }
}
