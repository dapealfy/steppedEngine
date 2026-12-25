use std::error::Error;

/// The graphics device that everything shares. A copy of it stands for the same one.
#[derive(Clone)]
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    pub fn open() -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::METAL,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
        // Run without those that are missing: the performance readout needs timestamps,
        // scans are compressed, and the GPU itself decides which plants to draw.
        let wanted = wgpu::Features::TIMESTAMP_QUERY
            | wgpu::Features::TEXTURE_COMPRESSION_BC
            | wgpu::Features::INDIRECT_FIRST_INSTANCE;
        let required_features = adapter.features() & wanted;
        // Growing plants around roads takes more lists than the usual eight, and
        // ground, buildings, light and plants together more than sixteen textures.
        let most = adapter.limits();
        let required_limits = wgpu::Limits {
            max_storage_buffers_per_shader_stage: most.max_storage_buffers_per_shader_stage.min(12),
            max_sampled_textures_per_shader_stage: most
                .max_sampled_textures_per_shader_stage
                .min(30),
            ..Default::default()
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("Terrain Studio"),
                required_features,
                required_limits,
                ..Default::default()
            }))?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }
}
