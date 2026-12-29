//! The textures of the ground. See surfaces.wgsl.

use std::path::Path;

use bytemuck::{Pod, Zeroable};
use studio_assets::ground::{GroundIndex, MATERIALS, Prepared};
use studio_assets::{Format, Pack};
use studio_core::Gpu;
use wgpu::util::DeviceExt;

/// Matches `Material` in surfaces.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Material {
    colour: [f32; 3],
    roughness: f32,
    /// Layer and metres.
    near: [f32; 2],
    far: [f32; 2],
}

pub struct Surfaces {
    pub colours: wgpu::TextureView,
    pub normals: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub materials: wgpu::Buffer,
}

impl Surfaces {
    /// Every material in its average colour, for when there are no textures.
    pub fn plain(gpu: &Gpu) -> Self {
        let layers = MATERIALS.len() as u32;
        let texture = |label, format, texels: &[u8]| {
            gpu.device.create_texture_with_data(
                &gpu.queue,
                &descriptor(label, format, 1, 1, layers),
                wgpu::util::TextureDataOrder::LayerMajor,
                texels,
            )
        };
        let middle = [128_u8; 4];
        let colours: Vec<u8> = MATERIALS
            .iter()
            .flat_map(|material| {
                let [r, g, b] = material.colour.map(studio_assets::srgb);
                [r, g, b, middle[0]]
            })
            .collect();
        let colours = texture("colours", wgpu::TextureFormat::Rgba8UnormSrgb, &colours);
        let normals = middle.repeat(MATERIALS.len());
        let normals = texture("normals", wgpu::TextureFormat::Rgba8Unorm, &normals);
        let materials = (0..).zip(&MATERIALS).map(|(layer, material)| Material {
            colour: material.colour,
            roughness: material.roughness,
            near: [layer as f32, material.near.metres],
            far: [layer as f32, material.far.metres],
        });
        Self::new(gpu, &colours, &normals, &materials.collect::<Vec<_>>())
    }

    /// Loads what `prepare-assets` has made: the scans, and the grass that was drawn for them
    /// if it is there.
    pub fn load(gpu: &Gpu, path: &Path) -> Result<Self, String> {
        let needed = wgpu::Features::TEXTURE_COMPRESSION_BC;
        if !gpu.device.features().contains(needed) {
            return Err("this GPU can't read compressed textures".into());
        }
        let mut pack: Pack<GroundIndex> = Pack::open(path)?;
        let (side, levels) = (pack.about.side, pack.about.levels);
        let scans = pack.about.layers.len() as u32;
        let fits = side.is_power_of_two() && side <= 4096 && levels == side.ilog2() + 1;
        if !fits || scans == 0 || pack.about.materials.len() != MATERIALS.len() {
            let path = path.display();
            return Err(format!("{path} was made by another version of the app"));
        }
        let drawn = Pack::<GroundIndex>::open(&path.with_file_name(studio_assets::sward::FILE));
        let mut drawn = drawn.ok().filter(|it| (it.about.side, it.about.levels) == (side, levels));
        let layers = scans + drawn.as_ref().map_or(0, |it| it.about.layers.len() as u32);
        let texture = |label, format| {
            let descriptor = descriptor(label, format, side, levels, layers);
            gpu.device.create_texture(&descriptor)
        };
        let colours = texture("colours", wgpu::TextureFormat::Bc7RgbaUnormSrgb);
        let normals = texture("normals", wgpu::TextureFormat::Bc5RgUnorm);
        for layer in 0..layers {
            let (pack, own) = match &mut drawn {
                Some(drawn) if layer >= scans => (drawn, layer - scans),
                _ => (&mut pack, layer),
            };
            for (texture, format, block) in [
                (&colours, Format::Colour, 2 * own),
                (&normals, Format::Pair, 2 * own + 1),
            ] {
                upload(gpu, texture, layer, format, &pack.read(block as usize)?)?;
            }
            // Lets go of the copy, so that not all of them pile up in memory.
            gpu.queue.submit([]);
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| error.to_string())?;
        }
        let material = |it: &Prepared, first: u32| Material {
            colour: it.colour,
            roughness: it.roughness,
            near: [(first + it.near.0) as f32, it.near.1],
            far: [(first + it.far.0) as f32, it.far.1],
        };
        let mut materials: Vec<Material> = pack.about.materials.iter().map(|it| material(it, 0)).collect();
        // What was drawn takes the place of the scan with the same name.
        for it in drawn.iter().flat_map(|it| &it.about.materials) {
            if let Some(index) = MATERIALS.iter().position(|known| known.name == it.name) {
                materials[index] = material(it, scans);
            }
        }
        Ok(Self::new(gpu, &colours, &normals, &materials))
    }

    fn new(
        gpu: &Gpu,
        colours: &wgpu::Texture,
        normals: &wgpu::Texture,
        materials: &[Material],
    ) -> Self {
        let view = |texture: &wgpu::Texture| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            })
        };
        Self {
            colours: view(colours),
            normals: view(normals),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("scans"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 8,
                ..Default::default()
            }),
            materials: gpu
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("materials"),
                    contents: bytemuck::cast_slice(materials),
                    usage: wgpu::BufferUsages::UNIFORM,
                }),
        }
    }
}

fn descriptor(
    label: &'static str,
    format: wgpu::TextureFormat,
    side: u32,
    levels: u32,
    layers: u32,
) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: layers,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }
}

/// Fills one layer of a compressed texture with all of its mip levels.
pub fn upload(
    gpu: &Gpu,
    texture: &wgpu::Texture,
    layer: u32,
    format: Format,
    blocks: &[u8],
) -> Result<(), String> {
    let mut rest = blocks;
    for level in 0..texture.mip_level_count() {
        let [width, height] = [texture.width(), texture.height()].map(|side| (side >> level).max(1));
        let Some((now, later)) = rest.split_at_checked(format.size(width, height)) else {
            return Err("a texture ends too early".into());
        };
        rest = later;
        // Blocks are never cut, so small levels are written as if they were larger.
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                mip_level: level,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: 0,
                    z: layer,
                },
                ..texture.as_image_copy()
            },
            now,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(format.row(width)),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: width.next_multiple_of(4),
                height: height.next_multiple_of(4),
                depth_or_array_layers: 1,
            },
        );
    }
    Ok(())
}
