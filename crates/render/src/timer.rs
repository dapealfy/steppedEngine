use std::cell::RefCell;
use std::sync::mpsc;

use studio_core::Gpu;

const TIME: u64 = size_of::<u64>() as u64;
/// How many passes a detailed measurement can tell apart.
const PARTS: u32 = 32;

/// Times the GPU from the start of a frame's first pass to the end of its last.
///
/// One measurement travels back at a time, so only every few frames are timed.
pub struct GpuTimer {
    queries: wgpu::QuerySet,
    /// The first two are for the whole frame, two more for each of its parts.
    count: u32,
    resolved: wgpu::Buffer,
    readback: wgpu::Buffer,
    arriving: Option<mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>>,
    milliseconds_per_tick: f32,
    /// The passes of this frame in a detailed measurement, in their order.
    parts: RefCell<Vec<&'static str>>,
    /// What each pass took in the last detailed measurement that has arrived.
    pub latest: Vec<(&'static str, f32)>,
}

impl GpuTimer {
    /// `None` if this GPU cannot time itself.
    pub fn new(gpu: &Gpu) -> Option<Self> {
        Self::with(gpu, 2)
    }

    /// Times every pass on its own as well. For measurements only, because the
    /// GPU can't overlap passes as freely then.
    pub fn detailed(gpu: &Gpu) -> Option<Self> {
        Self::with(gpu, 2 + 2 * PARTS)
    }

    fn with(gpu: &Gpu, count: u32) -> Option<Self> {
        if !gpu
            .device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
        {
            return None;
        }
        let buffer = |usage| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("frame times"),
                size: u64::from(count) * TIME,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame times"),
                ty: wgpu::QueryType::Timestamp,
                count,
            }),
            count,
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            readback: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            arriving: None,
            milliseconds_per_tick: gpu.queue.get_timestamp_period() / 1e6,
            parts: RefCell::default(),
            latest: Vec::new(),
        })
    }

    pub fn first_pass(&self) -> wgpu::ComputePassTimestampWrites<'_> {
        let own = self.part("sky maps");
        wgpu::ComputePassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: own.map(|it| it + 1),
        }
    }

    pub fn last_pass(&self) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(1),
        }
    }

    /// Where the two times of another part go, in a detailed measurement.
    fn part(&self, name: &'static str) -> Option<u32> {
        let mut parts = self.parts.borrow_mut();
        let first = 2 + 2 * parts.len() as u32;
        (first + 1 < self.count).then(|| {
            parts.push(name);
            first
        })
    }

    /// For a render pass between the first and the last.
    pub fn render_pass(&self, name: &'static str) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        self.part(name).map(|own| wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(own),
            end_of_pass_write_index: Some(own + 1),
        })
    }

    /// For a compute pass between the first and the last.
    pub fn compute_pass(&self, name: &'static str) -> Option<wgpu::ComputePassTimestampWrites<'_>> {
        self.part(name).map(|own| wgpu::ComputePassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(own),
            end_of_pass_write_index: Some(own + 1),
        })
    }

    /// Sends the frame's times back. Call once its passes are recorded.
    pub fn finish(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if self.arriving.is_some() {
            return;
        }
        let used = 2 + 2 * self.parts.borrow().len() as u32;
        encoder.resolve_query_set(&self.queries, 0..used, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.readback, 0, u64::from(used) * TIME);
        let (sender, receiver) = mpsc::channel();
        encoder.map_buffer_on_submit(&self.readback, wgpu::MapMode::Read, .., move |result| {
            // The receiver is gone if the timer was dropped meanwhile.
            let _ = sender.send(result);
        });
        self.arriving = Some(receiver);
    }

    /// Milliseconds the GPU spent on a recent frame, if a new measurement has arrived.
    pub fn take(&mut self, gpu: &Gpu) -> Option<f32> {
        let (whole, parts) = self.take_parts(gpu)?;
        self.latest = parts;
        Some(whole)
    }

    /// The same, with what each pass took. The GPU begins a pass while it still
    /// works on the one before, so each counts from where that one ended.
    pub fn take_parts(&mut self, gpu: &Gpu) -> Option<(f32, Vec<(&'static str, f32)>)> {
        // A lost device is reported by the calls that draw.
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        let mapped = self.arriving.as_ref()?.try_recv().ok()?;
        self.arriving = None;
        mapped.ok()?;
        let times: Vec<u64> =
            bytemuck::pod_collect_to_vec(&self.readback.get_mapped_range(..).ok()?);
        self.readback.unmap();
        let between = |start: u64, end: u64| end.saturating_sub(start) as f32 * self.milliseconds_per_tick;
        let mut before = times[0];
        let mut taken = Vec::new();
        for (index, name) in self.parts.take().into_iter().enumerate() {
            let (start, end) = (times[2 + 2 * index], times[3 + 2 * index]);
            // What was not measured lies in between.
            if index > 0 && start > before {
                taken.push(("between", between(before, start)));
                before = start;
            }
            taken.push((name, between(before, end)));
            before = before.max(end);
        }
        let whole = between(times[0], times[1]);
        if !taken.is_empty() {
            taken.push(("output", between(before, times[1])));
        }
        (whole > 0.0).then_some((whole, taken))
    }
}
