//! What the app costs: frame times, memory and heat.

use std::time::{Duration, Instant};

use objc2_foundation::{NSProcessInfo, NSProcessInfoThermalState};

/// Budgets from the brief, in bytes.
pub const MEMORY_NORMAL: u64 = 2_500_000_000;
pub const MEMORY_LIMIT: u64 = 3_500_000_000;
pub const FPS_FLOOR: f32 = 30.0;

/// The cost of one frame.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// Seconds since the frame before, or `None` after a pause.
    pub interval: Option<f32>,
    pub cpu_ms: f32,
    /// Only every few frames are timed on the GPU.
    pub gpu_ms: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Reading {
    /// `None` while idle, when there is no frame rate to speak of.
    pub fps: Option<f32>,
    pub cpu_ms: Option<f32>,
    pub gpu_ms: Option<f32>,
    pub memory: u64,
}

/// Averages frames into a reading that changes slowly enough to be read.
pub struct Meter {
    reading: Reading,
    since: Instant,
    frames: Vec<Frame>,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            reading: Reading {
                memory: memory().now,
                ..Default::default()
            },
            since: Instant::now(),
            frames: Vec::new(),
        }
    }
}

impl Meter {
    pub fn reading(&self) -> Reading {
        self.reading
    }

    pub fn add(&mut self, frame: Frame) {
        if frame.interval.is_none() {
            // What came before the pause says nothing about now.
            self.frames.clear();
        }
        self.frames.push(frame);
        if self.since.elapsed() >= Duration::from_millis(500) {
            self.reading = Reading {
                fps: average(self.frames.iter().filter_map(|f| f.interval)).map(|s| 1.0 / s),
                cpu_ms: average(self.frames.iter().map(|f| f.cpu_ms)),
                gpu_ms: average(self.frames.iter().filter_map(|f| f.gpu_ms))
                    .or(self.reading.gpu_ms),
                memory: memory().now,
            };
            self.frames.clear();
            self.since = Instant::now();
        }
    }
}

/// Records a whole run and prints a line for every minute, so that slowing
/// down as the machine warms up is plain to see.
pub struct Bench {
    length: Duration,
    started: Instant,
    minute: u32,
    frames: Vec<Frame>,
}

impl Bench {
    pub fn new(length: Duration) -> Self {
        Self {
            length,
            started: Instant::now(),
            minute: 0,
            frames: Vec::new(),
        }
    }

    pub fn seconds(&self) -> f32 {
        self.started.elapsed().as_secs_f32()
    }

    /// Returns true once the run is over. `setting` says what is being drawn.
    pub fn add(&mut self, frame: Frame, setting: impl FnOnce() -> String) -> bool {
        if self.minute == 0 {
            println!("{}", setting());
            println!("minute  frames    fps  slowest 1%  GPU ms  CPU ms  memory MB  thermal state");
            self.minute = 1;
            self.started = Instant::now();
        }
        self.frames.push(frame);
        let elapsed = self.started.elapsed();
        let over = elapsed >= self.length;
        if over || elapsed >= Duration::from_secs(60) * self.minute {
            self.print_minute();
            self.minute += 1;
            self.frames.clear();
        }
        if over {
            println!("peak memory {} MB", memory().peak / 1_000_000);
        }
        over
    }

    /// Ends a run before its time: the last minute so far, and the peak of memory.
    pub fn finish(&mut self) {
        if !self.frames.is_empty() {
            self.print_minute();
            self.frames.clear();
        }
        println!("peak memory {} MB", memory().peak / 1_000_000);
    }

    fn print_minute(&self) {
        let mut intervals: Vec<f32> = self.frames.iter().filter_map(|f| f.interval).collect();
        intervals.sort_by(|a, b| b.total_cmp(a));
        let slowest = intervals.len().div_ceil(100);
        let fps = |seconds: Option<f32>| seconds.map_or(0.0, |s| 1.0 / s);
        println!(
            "{:>6}  {:>6}  {:>5.1}  {:>10.1}  {:>6.2}  {:>6.2}  {:>9}  {}",
            self.minute,
            self.frames.len(),
            fps(average(intervals.iter().copied())),
            fps(average(intervals[..slowest].iter().copied())),
            average(self.frames.iter().filter_map(|f| f.gpu_ms)).unwrap_or_default(),
            average(self.frames.iter().map(|f| f.cpu_ms)).unwrap_or_default(),
            memory().now / 1_000_000,
            thermal_state(),
        );
    }
}

fn average(values: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
    (count > 0).then(|| sum / count as f32)
}

pub struct Memory {
    pub now: u64,
    pub peak: u64,
}

/// Memory charged to this process, the way Activity Monitor counts it. On
/// Apple silicon that includes what the GPU uses.
pub fn memory() -> Memory {
    // SAFETY: all fields are plain integers, for which zero is a valid value.
    let mut usage: libc::rusage_info_v4 = unsafe { std::mem::zeroed() };
    // SAFETY: RUSAGE_INFO_V4 asks for exactly the struct that the pointer refers to.
    let status = unsafe {
        libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            (&raw mut usage).cast(),
        )
    };
    debug_assert_eq!(status, 0, "a process may always ask about itself");
    Memory {
        now: usage.ri_phys_footprint,
        // The system reads one after the other, while the other threads go on.
        peak: usage.ri_lifetime_max_phys_footprint.max(usage.ri_phys_footprint),
    }
}

fn thermal_state() -> &'static str {
    match NSProcessInfo::processInfo().thermalState() {
        NSProcessInfoThermalState::Nominal => "nominal",
        NSProcessInfoThermalState::Fair => "fair",
        NSProcessInfoThermalState::Serious => "serious",
        NSProcessInfoThermalState::Critical => "critical",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_grows_with_what_is_used() {
        let before = memory();
        let block = vec![1_u8; 64_000_000];
        let after = memory();
        assert!(std::hint::black_box(&block).contains(&1));
        assert!(after.now >= before.now + 50_000_000);
        assert!(after.peak >= after.now);
    }

    #[test]
    fn pauses_do_not_count_as_slow_frames() {
        let mut meter = Meter::default();
        let frame = |interval| Frame {
            interval,
            cpu_ms: 1.0,
            gpu_ms: None,
        };
        meter.add(frame(None));
        for _ in 0..9 {
            meter.add(frame(Some(0.02)));
        }
        meter.since -= Duration::from_secs(1);
        meter.add(frame(Some(0.02)));
        assert!((meter.reading().fps.unwrap() - 50.0).abs() < 0.1);
    }
}
