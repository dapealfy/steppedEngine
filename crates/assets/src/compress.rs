//! Squeezes images into the blocks of 4 by 4 pixels that GPUs read directly.

use std::sync::Mutex;
use std::thread;

use block_compression::decode::decompress_blocks_as_rgba8;
use block_compression::encode::compress_rgba8;
use block_compression::{BC7Settings, CompressionVariant};

use crate::Image;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// A colour, and a number of its own in alpha (BC7).
    Colour,
    /// Two numbers that have nothing to do with each other (BC5).
    Pair,
    /// Four plain numbers (BC7).
    Numbers,
}

impl Format {
    fn variant(self) -> CompressionVariant {
        match self {
            Self::Colour | Self::Numbers => CompressionVariant::BC7(BC7Settings::alpha_fast()),
            Self::Pair => CompressionVariant::BC5,
        }
    }

    /// Bytes for one row of blocks.
    pub fn row(self, width: u32) -> u32 {
        self.variant().bytes_per_row(width)
    }

    /// Bytes for a whole image.
    pub fn size(self, width: u32, height: u32) -> usize {
        self.variant().blocks_byte_size(width, height)
    }
}

/// Compresses an image with most of the processor's cores.
pub fn compress(image: &Image, format: Format) -> Vec<u8> {
    /// Rows of blocks that are done in one go.
    const STRIP: usize = 8;
    let image = padded(image);
    let mut blocks = vec![0; format.size(image.width, image.height)];
    let row = format.row(image.width) as usize;
    let stride = image.width as usize * 4;
    let pixels: &[u8] = bytemuck::cast_slice(&image.pixels);
    let strips = blocks
        .chunks_mut(STRIP * row)
        .zip(pixels.chunks(STRIP * 4 * stride));
    let strips = Mutex::new(strips);
    let cores = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..cores.saturating_sub(2).max(1) {
            scope.spawn(|| {
                loop {
                    let next = strips.lock().expect("no other thread panics").next();
                    let Some((blocks, pixels)) = next else {
                        break;
                    };
                    let height = (pixels.len() / stride) as u32;
                    let width = image.width;
                    compress_rgba8(
                        format.variant(),
                        pixels,
                        blocks,
                        width,
                        height,
                        stride as u32,
                    );
                }
            });
        }
    });
    blocks
}

/// Repeats the last pixels until whole blocks are full.
fn padded(image: &Image) -> Image {
    let width = image.width.next_multiple_of(4);
    let height = image.height.next_multiple_of(4);
    let pixels = (0..width * height).map(|index| {
        let x = (index % width).min(image.width - 1);
        let y = (index / width).min(image.height - 1);
        image.pixels[(y * image.width + x) as usize]
    });
    Image {
        width,
        height,
        pixels: pixels.collect(),
    }
}

/// The picture that was compressed, nearly as it was.
pub fn decompress(blocks: &[u8], format: Format, width: u32, height: u32) -> Image {
    let mut bytes = vec![0; (width * height * 4) as usize];
    decompress_blocks_as_rgba8(format.variant(), width, height, blocks, &mut bytes);
    let pixels = bytes.as_chunks::<4>().0.to_vec();
    Image { width, height, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_look_the_same_after_compression() {
        let (width, height) = (64, 36);
        let pixels = (0..width * height).map(|i| {
            let (x, y) = (i % width, i / width);
            [x * 3, y * 5, 90, (x + y) * 2].map(|value| value as u8)
        });
        let image = Image {
            width,
            height,
            pixels: pixels.collect(),
        };
        for (format, channels) in [(Format::Colour, 4), (Format::Pair, 2)] {
            let blocks = compress(&image, format);
            assert_eq!(blocks.len(), (width * height) as usize);
            let mut back = vec![0; (width * height * 4) as usize];
            decompress_blocks_as_rgba8(format.variant(), width, height, &blocks, &mut back);
            let (back, _) = back.as_chunks::<4>();
            for (old, new) in image.pixels.iter().zip(back) {
                for (old, new) in old.iter().zip(new).take(channels) {
                    assert!(old.abs_diff(*new) < 8, "{old} became {new}");
                }
            }
        }
    }

    #[test]
    fn tiny_images_fill_a_block() {
        let image = Image {
            width: 1,
            height: 2,
            pixels: vec![[200; 4]; 2],
        };
        assert_eq!(compress(&image, Format::Colour).len(), 16);
    }
}
