//! Heightmaps as files.

use std::fs;
use std::io::{BufReader, BufWriter, Cursor};
use std::path::Path;

use crate::Picture;

impl Picture {
    /// The largest side that the GPU takes.
    pub const MAX_SIDE: usize = 8192;

    /// Reads a PNG, or a square of raw 16-bit heights (`.raw` or `.r16`, low
    /// byte first, the way Unity writes them). Also returns how many bits each
    /// height had, because slopes made from 8 bits have steps.
    pub fn read(path: &Path) -> Result<(Self, u32), String> {
        let extension = path.extension().and_then(|it| it.to_str()).unwrap_or("");
        let read = || fs::read(path).map_err(|error| error.to_string());
        match extension.to_ascii_lowercase().as_str() {
            "png" => Self::from_png(&read()?),
            "raw" | "r16" => Ok((Self::from_raw(&read()?)?, 16)),
            _ => Err("only PNG, RAW and R16 files can be heightmaps".into()),
        }
    }

    fn from_raw(bytes: &[u8]) -> Result<Self, String> {
        let side = (bytes.len() / 2).isqrt();
        if side < 2 || side * side * 2 != bytes.len() {
            return Err(format!(
                "{} bytes are not a square of 16-bit heights",
                bytes.len()
            ));
        }
        let (pairs, _) = bytes.as_chunks::<2>();
        let values = pairs.iter().map(|pair| u16::from_le_bytes(*pair));
        Self::checked(side, side, values.collect())
    }

    pub(crate) fn from_png(bytes: &[u8]) -> Result<(Self, u32), String> {
        let mut decoder = png::Decoder::new(BufReader::new(Cursor::new(bytes)));
        // Colour tables and shades of fewer than 8 bits become plain bytes.
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
        let size = reader.output_buffer_size().ok_or("it is too large")?;
        let mut pixels = vec![0; size];
        let info = reader
            .next_frame(&mut pixels)
            .map_err(|error| error.to_string())?;
        pixels.truncate(info.buffer_size());
        let channels = info.color_type.samples();
        // Transparency says nothing about height.
        let colours = if channels > 2 { 3 } else { 1 };
        let mean = |samples: &mut dyn Iterator<Item = u32>| {
            (samples.take(colours).sum::<u32>() / colours as u32) as u16
        };
        let (values, bits) = if info.bit_depth == png::BitDepth::Sixteen {
            let pixel = |bytes: &[u8]| {
                let (pairs, _) = bytes.as_chunks::<2>();
                mean(&mut pairs.iter().map(|&pair| u16::from_be_bytes(pair).into()))
            };
            (pixels.chunks(2 * channels).map(pixel).collect(), 16)
        } else {
            // 255 becomes 65535.
            let pixel = |bytes: &[u8]| mean(&mut bytes.iter().map(|&byte| u32::from(byte) * 257));
            (pixels.chunks(channels).map(pixel).collect(), 8)
        };
        let picture = Self::checked(info.width as usize, info.height as usize, values)?;
        Ok((picture, bits))
    }

    fn checked(width: usize, height: usize, values: Vec<u16>) -> Result<Self, String> {
        if width.max(height) > Self::MAX_SIDE || width.min(height) < 2 {
            return Err(format!(
                "it is {width} x {height} pixels, but must have from 2 to {} a side",
                Self::MAX_SIDE
            ));
        }
        Ok(Self {
            width,
            height,
            values,
        })
    }

    /// The same picture as a grey PNG with 16 bits.
    pub(crate) fn to_png(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        let (width, height) = (self.width as u32, self.height as u32);
        let mut encoder = png::Encoder::new(BufWriter::new(&mut bytes), width, height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(png::BitDepth::Sixteen);
        let pixels: Vec<u8> = self.values.iter().flat_map(|v| v.to_be_bytes()).collect();
        let mut writer = encoder.write_header().expect("memory takes everything");
        writer
            .write_image_data(&pixels)
            .expect("there is one value for each pixel");
        writer.finish().expect("memory takes everything");
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_survive_as_png() {
        let picture = Picture {
            width: 3,
            height: 2,
            values: vec![0, 1, 256, 40_000, 65_534, 65_535],
        };
        assert_eq!(Picture::from_png(&picture.to_png()), Ok((picture, 16)));
    }

    #[test]
    fn colours_with_eight_bits_fill_the_whole_range() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        let pixels = [
            [0, 0, 0, 255],
            [255, 255, 255, 0],
            [30, 60, 90, 9],
            [1, 1, 1, 1],
        ];
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(pixels.as_flattened()).unwrap();
        writer.finish().unwrap();
        let (picture, bits) = Picture::from_png(&bytes).unwrap();
        assert_eq!(picture.values, [0, 65_535, 60 * 257, 257]);
        assert_eq!(bits, 8);
    }

    #[test]
    fn raw_files_must_be_square() {
        let raw = [1_u16, 2, 3, 500].map(u16::to_le_bytes);
        let picture = Picture::from_raw(raw.as_flattened()).unwrap();
        assert_eq!((picture.width, picture.values[3]), (2, 500));
        assert!(Picture::from_raw(&[0; 6]).is_err());
        assert!(Picture::from_raw(&[]).is_err());
        assert!(Picture::from_png(b"not a picture").is_err());
    }
}
