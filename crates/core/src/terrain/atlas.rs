use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use wgpu::util::DeviceExt;

use crate::{Gpu, Raster, Tile};

/// Tiles a side of a page. Matches layers.wgsl.
const ACROSS: u32 = 8;
const PER_PAGE: u32 = ACROSS * ACROSS;

/// The painted tiles on the GPU. All maps share them, so memory follows what
/// is painted, not how many maps there are.
pub struct Atlas {
    /// A stack of pages full of tiles. The first place always stays blank.
    pages: wgpu::Texture,
    /// The place of each tile, by its address. Holding on to the tiles keeps
    /// their addresses from being used again for others.
    places: HashMap<usize, (u32, Arc<Tile>)>,
    free: Vec<u32>,
}

impl Atlas {
    pub fn new(gpu: &Gpu) -> Self {
        Self::with_pages(gpu, 1)
    }

    fn with_pages(gpu: &Gpu, pages: u32) -> Self {
        let side = ACROSS * Raster::TILE as u32;
        let pages = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("painted tiles"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: pages,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self {
            free: (1..pages.depth_or_array_layers() * PER_PAGE)
                .rev()
                .collect(),
            places: HashMap::new(),
            pages,
        }
    }

    pub fn view(&self) -> wgpu::TextureView {
        self.pages.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
    }

    /// Uploads whatever is missing of these maps.
    pub fn hold(&mut self, gpu: &Gpu, maps: &[&Raster]) {
        let tiles = || maps.iter().flat_map(|map| map.tiles().iter().flatten());
        let missing = tiles().filter(|tile| !self.places.contains_key(&tile.address()));
        if missing.count() > self.free.len() {
            // Tiles that only old versions have make room.
            let wanted: HashSet<usize> = tiles().map(Tile::address).collect();
            let free = &mut self.free;
            self.places.retain(|tile, (place, _)| {
                let keep = wanted.contains(tile);
                if !keep {
                    free.push(*place);
                }
                keep
            });
            if wanted.len() > self.places.len() + self.free.len() {
                let pages = (wanted.len() as u32 + 1).div_ceil(PER_PAGE);
                *self = Self::with_pages(gpu, pages.next_power_of_two());
            }
        }
        for tile in tiles() {
            if !self.places.contains_key(&tile.address()) {
                let place = self.free.pop().expect("there is room for all of them");
                self.upload(gpu, place, tile);
                self.places.insert(tile.address(), (place, tile.clone()));
            }
        }
    }

    fn upload(&self, gpu: &Gpu, place: u32, tile: &Tile) {
        let side = Raster::TILE as u32;
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: place % ACROSS * side,
                    y: place / ACROSS % ACROSS * side,
                    z: place / PER_PAGE,
                },
                ..self.pages.as_image_copy()
            },
            bytemuck::cast_slice(&tile.0),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * size_of::<f32>() as u32),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
    }

    /// The place of each tile of a held map, in rows from the north-west. 0
    /// stands for tiles that are blank.
    pub fn places(&self, map: &Raster) -> Vec<u32> {
        let place = |tile: &Arc<Tile>| self.places[&tile.address()].0;
        let tiles = map.tiles().iter();
        tiles.map(|tile| tile.as_ref().map_or(0, place)).collect()
    }

    /// A small map that says in which place each tile of a held map lies.
    /// Without a map everything is blank.
    pub fn index(&self, gpu: &Gpu, map: Option<&Raster>) -> wgpu::TextureView {
        let across = map.map_or(1, Raster::tiles_across) as u32;
        let places = map.map_or(vec![0], |map| self.places(map));
        let texture = gpu.device.create_texture_with_data(
            &gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("places of painted tiles"),
                size: wgpu::Extent3d {
                    width: across,
                    height: across,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            Default::default(),
            bytemuck::cast_slice(&places),
        );
        texture.create_view(&Default::default())
    }
}
