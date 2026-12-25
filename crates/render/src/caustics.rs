//! The nets of light that ripples throw onto the ground below shallow water.
//! See caustics.wgsl.

use studio_core::Gpu;
use wgpu::util::DeviceExt;

/// Pixels along each side.
const SIDE: u32 = 256;
/// Cells of the grid of rays along each side. Matches caustics.wgsl.
const CELLS: u32 = 128 + 2 * 10;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

pub struct Caustics {
    /// How much light there is, 1 on average: less than a metre below the
    /// surface, and a few metres below it.
    pub view: wgpu::TextureView,
    pipeline: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    /// Two triangles for each cell. Neighbours share their corners.
    grid: wgpu::Buffer,
}

impl Caustics {
    /// For waves with these slopes.
    pub fn new(gpu: &Gpu, leaning: &wgpu::TextureView) -> Self {
        let device = &gpu.device;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("light below water"),
            size: wgpu::Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("light below water"),
            source: wgpu::ShaderSource::Wgsl(wgsl!("shaders/caustics.wgsl").into()),
        });
        let added = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("light below water"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("ray"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("gathered"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState { color: added, alpha: added }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("waves that repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("light below water"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(leaning) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let grid = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("grid of rays"),
            contents: bytemuck::cast_slice::<u16, u8>(&grid()),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self { view: texture.create_view(&Default::default()), pipeline, group, grid }
    }

    pub fn cast(&self, encoder: &mut wgpu::CommandEncoder, timing: Option<wgpu::RenderPassTimestampWrites<'_>>) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("light below water"),
            timestamp_writes: timing,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_index_buffer(self.grid.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..CELLS * CELLS * 6, 0, 0..2);
    }
}

/// The corners of all triangles, as numbers of points in a grid.
fn grid() -> Vec<u16> {
    const ROW: u32 = CELLS + 1;
    (0..CELLS * CELLS)
        .flat_map(|cell| {
            let first = cell / CELLS * ROW + cell % CELLS;
            [first, first + 1, first + ROW, first + ROW, first + 1, first + ROW + 1]
        })
        .map(|it| it as u16)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// They once had no area, and no light ever reached the ground below water.
    #[test]
    fn triangles_cover_the_grid_once() {
        let row = i64::from(CELLS) + 1;
        let place = |it: u16| (i64::from(it) % row, i64::from(it) / row);
        let twice: Vec<_> = grid()
            .chunks_exact(3)
            .map(|it| {
                let [a, b, c] = [place(it[0]), place(it[1]), place(it[2])];
                (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)
            })
            .collect();
        assert!(twice.iter().all(|&area| area == 1), "each is half a cell, all turned the same way");
        assert_eq!(twice.len() as u32, 2 * CELLS * CELLS);
        assert_eq!(grid().iter().max(), Some(&((row * row - 1) as u16)));
    }
}
