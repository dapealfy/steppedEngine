//! Roads on the GPU. The ground shader draws them onto the terrain: see
//! roads.wgsl. What stands out of the ground is drawn as meshes.

use std::sync::Arc;

use studio_core::{Gpu, Network, PackedPiece};
use wgpu::util::DeviceExt;

/// What shaders look up to find the roads near a place.
pub struct Lists {
    pub pieces: wgpu::Buffer,
    pub tiles: wgpu::Buffer,
    pub marks: wgpu::Buffer,
    pub falls: wgpu::Buffer,
}

impl Lists {
    fn new(gpu: &Gpu, network: &Network) -> Self {
        let list = |label, bytes: &[u8], least: usize| {
            // A list can't be empty.
            let mut contents = bytes.to_vec();
            contents.resize(bytes.len().max(least), 0);
            gpu.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: &contents,
                    usage: wgpu::BufferUsages::STORAGE,
                })
        };
        // Without roads, every square of the largest world is empty.
        let squares = (network.size.max(8192.0) / Network::NEAR_TILE) as usize;
        Self {
            pieces: list(
                "roads",
                bytemuck::cast_slice(&network.pieces),
                size_of::<PackedPiece>(),
            ),
            tiles: list(
                "where roads are",
                bytemuck::cast_slice(&network.near.words),
                if network.is_empty() {
                    squares * squares * 4
                } else {
                    4
                },
            ),
            marks: list("marks on roads", bytemuck::cast_slice(&network.marks), 4),
            falls: list("waterfalls", bytemuck::cast_slice(&network.falls), 48),
        }
    }
}

pub struct Roads {
    network: Arc<Network>,
    pub lists: Lists,
}

impl Roads {
    pub fn new(gpu: &Gpu) -> Self {
        let network = Arc::new(Network::default());
        Self {
            lists: Lists::new(gpu, &network),
            network,
        }
    }

    /// Takes over the roads of a scene, if they are others than before.
    pub fn follow(&mut self, gpu: &Gpu, network: &Arc<Network>) {
        if Arc::ptr_eq(&self.network, network) {
            return;
        }
        if self.network != *network {
            self.lists = Lists::new(gpu, network);
        }
        self.network = network.clone();
    }
}
