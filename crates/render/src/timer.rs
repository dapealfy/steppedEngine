use std::sync::mpsc;

use studio_core::Gpu;

const BYTES: u64 = 2 * size_of::<u64>() as u64;

/// Times the GPU from the start of a frame's first pass to the end of its last.
///
/// One measurement travels back at a time, so only every few frames are timed.
pub struct GpuTimer {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    readback: wgpu::Buffer,
    arriving: Option<mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>>,
    milliseconds_per_tick: f32,
}

impl GpuTimer {
    /// `None` if this GPU cannot time itself.
    pub fn new(gpu: &Gpu) -> Option<Self> {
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
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame times"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            readback: buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            arriving: None,
            milliseconds_per_tick: gpu.queue.get_timestamp_period() / 1e6,
        })
    }

    pub fn first_pass(&self) -> wgpu::ComputePassTimestampWrites<'_> {
        wgpu::ComputePassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: None,
        }
    }

    pub fn last_pass(&self) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: None,
            end_of_pass_write_index: Some(1),
        }
    }

    /// Sends the frame's times back. Call once its passes are recorded.
    pub fn finish(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if self.arriving.is_some() {
            return;
        }
        encoder.resolve_query_set(&self.queries, 0..2, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.readback, 0, BYTES);
        let (sender, receiver) = mpsc::channel();
        encoder.map_buffer_on_submit(&self.readback, wgpu::MapMode::Read, .., move |result| {
            // The receiver is gone if the timer was dropped meanwhile.
            let _ = sender.send(result);
        });
        self.arriving = Some(receiver);
    }

    /// Milliseconds the GPU spent on a recent frame, if a new measurement has arrived.
    pub fn take(&mut self, gpu: &Gpu) -> Option<f32> {
        // A lost device is reported by the calls that draw.
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        let mapped = self.arriving.as_ref()?.try_recv().ok()?;
        self.arriving = None;
        mapped.ok()?;
        let [start, end]: [u64; 2] =
            bytemuck::pod_read_unaligned(&self.readback.get_mapped_range(..).ok()?);
        self.readback.unmap();
        let ticks = end.checked_sub(start).filter(|&ticks| ticks > 0)?;
        Some(ticks as f32 * self.milliseconds_per_tick)
    }
}
