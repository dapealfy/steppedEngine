use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::sync::LazyLock;

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

/// A picture with eight bits for red, green, blue and alpha, in rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 4]>,
}

/// What the numbers in an image stand for. That decides how pixels are averaged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    /// An sRGB colour, and any number in alpha.
    Colour,
    /// An sRGB colour, and how solid it is in alpha.
    Cutout,
    /// The first two parts of a direction, in red and green.
    Normal,
    /// Four plain numbers.
    Numbers,
}

impl Image {
    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        Self::decode(&bytes).map_err(|problem| format!("{}: {problem}", path.display()))
    }

    /// Reads a JPEG or a PNG.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.starts_with(&[0xff, 0xd8]) {
            from_jpeg(bytes)
        } else if bytes.starts_with(b"\x89PNG") {
            from_png(bytes)
        } else {
            Err("it is neither a JPEG nor a PNG".into())
        }
    }

    /// Writes a PNG to look at. Whatever is not solid shows a plain sky.
    pub fn write_for_viewing(&self, path: &Path) -> Result<(), String> {
        let problem = |error: &dyn std::fmt::Display| format!("{}: {error}", path.display());
        let file = fs::File::create(path).map_err(|error| problem(&error))?;
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        let pixels = self.pixels.iter().flat_map(|&[r, g, b, a]| {
            let over = |value: u8, sky: u32| {
                let (value, a) = (u32::from(value), u32::from(a));
                ((value * a + sky * (255 - a)) / 255) as u8
            };
            [over(r, 140), over(g, 165), over(b, 190)]
        });
        let pixels: Vec<u8> = pixels.collect();
        let mut writer = encoder.write_header().map_err(|error| problem(&error))?;
        writer
            .write_image_data(&pixels)
            .map_err(|error| problem(&error))
    }

    /// The same picture with half the pixels along each side.
    pub fn halved(&self, content: Content) -> Self {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let at = |x: u32, y: u32| {
            let (x, y) = (x.min(self.width - 1), y.min(self.height - 1));
            self.pixels[(y * self.width + x) as usize]
        };
        let pixels = (0..width * height).map(|index| {
            let (x, y) = (index % width * 2, index / width * 2);
            let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
            let mean = |channel: usize| {
                let sum: u32 = four.iter().map(|pixel| u32::from(pixel[channel])).sum();
                ((sum + 2) / 4) as u8
            };
            match content {
                Content::Colour => {
                    let light = |channel: usize| {
                        let sum: f32 = four.iter().map(|pixel| linear(pixel[channel])).sum();
                        srgb(sum * 0.25)
                    };
                    [light(0), light(1), light(2), mean(3)]
                }
                Content::Cutout => {
                    // Empty pixels have next to no say in the colour.
                    let weight = |pixel: &[u8; 4]| f32::from(pixel[3]) + 0.5;
                    let whole: f32 = four.iter().map(weight).sum();
                    let light = |channel: usize| {
                        let parts = four.iter().map(|it| linear(it[channel]) * weight(it));
                        srgb(parts.sum::<f32>() / whole)
                    };
                    [light(0), light(1), light(2), mean(3)]
                }
                Content::Normal => {
                    let mut sum = [0.0_f32; 3];
                    for pixel in four {
                        let normal = direction([pixel[0], pixel[1]]);
                        sum.iter_mut()
                            .zip(normal)
                            .for_each(|(sum, part)| *sum += part);
                    }
                    let length = sum.iter().map(|part| part * part).sum::<f32>().sqrt();
                    let part = |axis: usize| unsigned(sum[axis] / length.max(1e-6));
                    [part(0), part(1), mean(2), mean(3)]
                }
                Content::Numbers => [mean(0), mean(1), mean(2), mean(3)],
            }
        });
        Self {
            width,
            height,
            pixels: pixels.collect(),
        }
    }

    /// The picture as a square with `side` pixels along each side.
    pub fn fitted(&self, side: u32) -> Self {
        let mut image = self.clone();
        while image.width.min(image.height) >= 2 * side {
            image = image.halved(Content::Cutout);
        }
        if (image.width, image.height) == (side, side) {
            return image;
        }
        let at = |x: i64, y: i64| {
            let x = x.clamp(0, i64::from(image.width) - 1);
            let y = y.clamp(0, i64::from(image.height) - 1);
            image.pixels[(y * i64::from(image.width) + x) as usize]
        };
        let pixels = (0..side * side).map(|index| {
            let place = |at: u32, size: u32| (at as f32 + 0.5) / side as f32 * size as f32 - 0.5;
            let (x, y) = (
                place(index % side, image.width),
                place(index / side, image.height),
            );
            let (left, top) = (x.floor(), y.floor());
            let (s, t) = (x - left, y - top);
            let (left, top) = (left as i64, top as i64);
            let four = [
                (at(left, top), (1.0 - s) * (1.0 - t)),
                (at(left + 1, top), s * (1.0 - t)),
                (at(left, top + 1), (1.0 - s) * t),
                (at(left + 1, top + 1), s * t),
            ];
            std::array::from_fn(|channel| {
                let parts = four
                    .iter()
                    .map(|(pixel, share)| f32::from(pixel[channel]) * share);
                parts.sum::<f32>().round() as u8
            })
        });
        Self {
            width: side,
            height: side,
            pixels: pixels.collect(),
        }
    }

    /// The picture, and smaller and smaller versions down to a single pixel.
    pub fn levels(self, content: Content) -> Vec<Self> {
        let mut levels = vec![self];
        while let Some(last) = levels.last().filter(|last| last.width.max(last.height) > 1) {
            let next = last.halved(content);
            levels.push(next);
        }
        levels
    }
}

/// How much light an sRGB value stands for, from 0 to 1.
pub fn linear(value: u8) -> f32 {
    static TABLE: LazyLock<[f32; 256]> = LazyLock::new(|| {
        std::array::from_fn(|index| {
            let value = index as f32 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    TABLE[usize::from(value)]
}

/// The sRGB value for an amount of light.
pub fn srgb(light: f32) -> u8 {
    let light = light.clamp(0.0, 1.0);
    let value = if light <= 0.0031308 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    };
    (value * 255.0).round() as u8
}

/// A number from -1 to 1 as a byte.
fn unsigned(part: f32) -> u8 {
    ((part * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8
}

/// The direction that two bytes stand for. It always points out of the surface.
fn direction([x, y]: [u8; 2]) -> [f32; 3] {
    let [x, y] = [x, y].map(|part| f32::from(part) / 127.5 - 1.0);
    [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
}

fn from_jpeg(bytes: &[u8]) -> Result<Image, String> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let pixels = decoder.decode().map_err(|error| error.to_string())?;
    let (width, height) = decoder.dimensions().ok_or("it has no size")?;
    whole(width as u32, height as u32, pixels)
}

fn from_png(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    let all = png::Transformations::normalize_to_color8() | png::Transformations::ALPHA;
    decoder.set_transformations(all);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let size = reader.output_buffer_size().ok_or("it is too large")?;
    let mut buffer = vec![0; size];
    let frame = reader
        .next_frame(&mut buffer)
        .map_err(|error| error.to_string())?;
    buffer.truncate(frame.buffer_size());
    let pixels = match frame.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::GrayscaleAlpha => {
            let (pairs, _) = buffer.as_chunks::<2>();
            pairs.iter().flat_map(|&[v, a]| [v, v, v, a]).collect()
        }
        other => return Err(format!("it has unexpected colours: {other:?}")),
    };
    whole(frame.width, frame.height, pixels)
}

fn whole(width: u32, height: u32, bytes: Vec<u8>) -> Result<Image, String> {
    let (pixels, rest) = bytes.as_chunks::<4>();
    if width == 0 || pixels.len() != width as usize * height as usize || !rest.is_empty() {
        return Err("it ends too early".into());
    }
    Ok(Image {
        width,
        height,
        pixels: pixels.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_is_averaged_and_not_its_code() {
        let checks = Image {
            width: 2,
            height: 2,
            pixels: vec![[0, 0, 0, 10], [255; 4], [255; 4], [0, 0, 0, 10]],
        };
        // Half the light of white is 188 in sRGB.
        let one = checks.halved(Content::Colour);
        assert_eq!(one.pixels, [[188, 188, 188, 133]]);
        assert_eq!(checks.halved(Content::Numbers).pixels[0][0], 128);
    }

    #[test]
    fn averaged_directions_keep_their_length() {
        let lean = |x: u8| [x, 128, 0, 0];
        let ridge = Image {
            width: 2,
            height: 1,
            pixels: vec![lean(230), lean(26)],
        };
        let [x, y, ..] = ridge.halved(Content::Normal).pixels[0];
        assert!(x.abs_diff(128) < 2 && y.abs_diff(128) < 2, "{x}, {y}");
    }

    #[test]
    fn levels_end_with_a_single_pixel() {
        let image = Image {
            width: 8,
            height: 4,
            pixels: vec![[7; 4]; 32],
        };
        let levels = image.levels(Content::Numbers);
        let sizes: Vec<_> = levels.iter().map(|it| (it.width, it.height)).collect();
        assert_eq!(sizes, [(8, 4), (4, 2), (2, 1), (1, 1)]);
        assert!(
            levels
                .iter()
                .all(|it| it.pixels.iter().all(|p| *p == [7; 4]))
        );
    }

    #[test]
    fn pngs_come_back_with_all_channels() {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[1, 2, 3, 4, 5, 6]).unwrap();
        writer.finish().unwrap();
        let image = Image::decode(&bytes).unwrap();
        assert_eq!(image.pixels, [[1, 2, 3, 255], [4, 5, 6, 255]]);
        assert!(Image::decode(&bytes[..20]).is_err());
        assert!(Image::decode(b"GIF89a").is_err());
    }
}
