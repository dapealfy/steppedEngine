//! Maps with coordinates, for an AI that has to know where things are.

use glam::{UVec2, Vec2, uvec2, vec3};
use studio_mcp::Bounds;
use studio_render::Camera;

/// The camera is this many times further away than half the area is wide. From
/// so high up, mountains hardly lean outwards.
const HEIGHT: f32 = 60.0;

/// A camera whose picture is a map of an area at height `level`.
pub fn camera(area: &Bounds, level: f32) -> Camera {
    let half = 0.5 * (area.south - area.north);
    let eye = vec3(
        0.5 * (area.west + area.east),
        level + HEIGHT * half,
        0.5 * (area.north + area.south),
    );
    Camera {
        eye,
        heading: 0.0,
        pitch: -std::f32::consts::FRAC_PI_2,
        distance: Camera::MAX_DISTANCE,
        fov: 2.0 * (1.0 / HEIGHT).atan(),
    }
}

/// Draws lines of equal x and z with their numbers over a map. Pixels have four
/// bytes, and lines are white, so the order of the colours doesn't matter.
pub fn draw_grid(pixels: &mut [u8], size: UVec2, area: &Bounds) {
    let mut sheet = Sheet { pixels, size };
    let extent = Vec2::new(area.east - area.west, area.south - area.north);
    let step = step(extent.max_element());
    let lines = |from: f32, to: f32| {
        let (first, last) = ((from / step).ceil() as i32, (to / step).floor() as i32);
        (first..=last).map(move |index| index as f32 * step)
    };
    for x in lines(area.west, area.east) {
        let at = ((x - area.west) / extent.x * size.x as f32) as i32;
        sheet.fill(
            at,
            0,
            1,
            size.y as i32,
            255,
            if x == 0.0 { 0.55 } else { 0.28 },
        );
    }
    for z in lines(area.north, area.south) {
        let at = ((z - area.north) / extent.y * size.y as f32) as i32;
        sheet.fill(
            0,
            at,
            size.x as i32,
            1,
            255,
            if z == 0.0 { 0.55 } else { 0.28 },
        );
    }
    // Numbers last, so that no line crosses them.
    for x in lines(area.west, area.east) {
        let at = (x - area.west) / extent.x * size.x as f32;
        sheet.label(&format!("x{x}"), at as i32, 3 + CHARACTER.y as i32 / 2);
    }
    for z in lines(area.north, area.south) {
        let text = format!("z{z}");
        let half = (text.len() as u32 * CHARACTER.x / 2) as i32;
        let at = (z - area.north) / extent.y * size.y as f32;
        // Below the row of numbers for x.
        if at > 1.8 * CHARACTER.y as f32 {
            sheet.label(&text, half + 5, at as i32);
        }
    }
    sheet.label("N^", size.x as i32 - 24, 34);
}

/// Metres between two lines, so that there are about eight of them.
fn step(extent: f32) -> f32 {
    let rough = extent / 10.0;
    let magnitude = 10_f32.powf(rough.log10().floor());
    let factor = [1.0, 2.0, 5.0, 10.0];
    let fits = factor
        .into_iter()
        .find(|factor| factor * magnitude >= rough);
    fits.unwrap_or(10.0) * magnitude
}

struct Sheet<'a> {
    pixels: &'a mut [u8],
    size: UVec2,
}

/// Every dot of a letter is two pixels wide.
const DOT: u32 = 2;
/// Space for a letter, in pixels.
const CHARACTER: UVec2 = uvec2(6 * DOT, 9 * DOT);

impl Sheet<'_> {
    fn fill(&mut self, x: i32, y: i32, width: i32, height: i32, shade: u8, strength: f32) {
        let clip = |from: i32, length: i32, size: u32| {
            from.clamp(0, size as i32) as u32..(from + length).clamp(0, size as i32) as u32
        };
        for y in clip(y, height, self.size.y) {
            for x in clip(x, width, self.size.x) {
                let at = ((y * self.size.x + x) * 4) as usize;
                for channel in &mut self.pixels[at..at + 3] {
                    let old = f32::from(*channel);
                    *channel = (old + (f32::from(shade) - old) * strength) as u8;
                }
            }
        }
    }

    /// Writes text around a point, on a dark ground.
    fn label(&mut self, text: &str, x: i32, y: i32) {
        let width = text.len() as i32 * CHARACTER.x as i32;
        let left = (x - width / 2).clamp(2, (self.size.x as i32 - width - 2).max(2));
        let top = y - CHARACTER.y as i32 / 2;
        self.fill(left - 2, top, width + 2, CHARACTER.y as i32, 0, 0.6);
        for (index, letter) in text.chars().enumerate() {
            let corner = left + index as i32 * CHARACTER.x as i32;
            for (row, dots) in glyph(letter).into_iter().enumerate() {
                for column in (0..5).filter(|column| dots >> (4 - column) & 1 == 1) {
                    let dot = DOT as i32;
                    let (x, y) = (corner + column * dot, top + (row as i32 + 1) * dot);
                    self.fill(x, y, dot, dot, 255, 1.0);
                }
            }
        }
    }
}

/// Seven rows of five dots.
fn glyph(letter: char) -> [u8; 7] {
    match letter {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111,
        ],
        '3' => [
            0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        '-' => [0, 0, 0, 0b01110, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 0b00100, 0b00100],
        'x' => [0, 0, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
        'z' => [0, 0, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10101, 0b10011, 0b10001, 0b10001,
        ],
        '^' => [
            0b00100, 0b01110, 0b10101, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_stand_at_round_numbers() {
        for (extent, expected) in [
            (8192.0, 1000.0),
            (2048.0, 500.0),
            (900.0, 100.0),
            (60.0, 10.0),
        ] {
            assert_eq!(step(extent), expected, "{extent}");
        }
    }

    #[test]
    fn places_on_a_map_are_where_its_lines_say() {
        let area = Bounds {
            west: -1000.0,
            north: 500.0,
            east: 3000.0,
            south: 2500.0,
        };
        let camera = camera(&area, 10.0);
        let aspect = 2.0;
        for (x, z) in [(-1000.0, 500.0), (0.0, 1500.0), (2500.0, 2400.0)] {
            let offset = vec3(x, 10.0, z) - camera.eye;
            let ahead = offset.dot(camera.forward());
            let half = (camera.fov * 0.5).tan() * ahead;
            let across = offset.dot(camera.right()) / (half * aspect);
            let up = offset.dot(camera.up()) / half;
            let expected = ((x + 1000.0) / 2000.0 - 1.0, 1.0 - (z - 500.0) / 1000.0);
            assert!((across - expected.0).abs() < 1e-3, "{across} at {x}, {z}");
            assert!((up - expected.1).abs() < 1e-3, "{up} at {x}, {z}");
        }
        // The line of x = 0 is a quarter of the way across, below its number.
        let size = uvec2(400, 200);
        let mut pixels = vec![0; 400 * 200 * 4];
        draw_grid(&mut pixels, size, &area);
        let row = &pixels[75 * 400 * 4..76 * 400 * 4];
        let brightest = (60..400).max_by_key(|x| row[x * 4]).unwrap();
        assert_eq!(brightest, 100);
    }
}
