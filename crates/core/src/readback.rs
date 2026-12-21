use crate::Gpu;

/// Copies a colour texture back from the GPU: rows from the top, without
/// padding. Waits until it is done.
pub fn read_texture(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
    read_layer(gpu, texture, 0)
}

/// A 16-bit float as the GPU stores it, made into a 32-bit one.
pub fn half_to_float(bits: u16) -> f32 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 31);
    let fraction = f32::from(bits & 1023) / 1024.0;
    match exponent {
        0 => sign * fraction * 2_f32.powi(-14),
        31 => sign * f32::INFINITY,
        _ => sign * (1.0 + fraction) * 2_f32.powi(exponent - 15),
    }
}

/// The finest level of one layer of a texture, row after row without padding.
pub fn read_layer(gpu: &Gpu, texture: &wgpu::Texture, layer: u32) -> Vec<u8> {
    let pixel = texture
        .format()
        .block_copy_size(None)
        .expect("colour formats have a fixed pixel size");
    let row = texture.width() * pixel;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(padded) * u64::from(texture.height()),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d { x: 0, y: 0, z: layer },
            ..texture.as_image_copy()
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            depth_or_array_layers: 1,
            ..texture.size()
        },
    );
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., |result| {
        result.expect("a new readback buffer can be mapped");
    });
    gpu.queue.submit([encoder.finish()]);
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU finishes the copy");

    let bytes = buffer
        .get_mapped_range(..)
        .expect("the buffer was mapped above");
    let mut pixels = Vec::with_capacity((row * texture.height()) as usize);
    for line in bytes.chunks(padded as usize) {
        pixels.extend_from_slice(&line[..row as usize]);
    }
    pixels
}
