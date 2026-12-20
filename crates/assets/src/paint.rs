//! Draws triangles into images on the processor. That makes cards full of
//! leaves, and pictures of whole plants for when they are far away.

use glam::{Vec3, vec3};

use crate::{Image, srgb};

/// What a triangle leaves behind at one spot.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dab {
    /// In linear light.
    pub colour: Vec3,
    /// x to the right, y up, and z towards the viewer.
    pub normal: Vec3,
    /// Two more numbers from 0 to 1, for whatever the picture is made for.
    pub more: [f32; 2],
}

/// A square picture that remembers how near everything in it is.
pub struct Canvas {
    /// Pixels along each side of the finished picture.
    side: usize,
    /// Dots along each side of a pixel. Their average makes smooth edges.
    fine: usize,
    nearest: Vec<f32>,
    dabs: Vec<Dab>,
}

impl Canvas {
    pub fn new(side: usize, fine: usize) -> Self {
        let dots = (side * fine).pow(2);
        Self {
            side,
            fine,
            nearest: vec![f32::MIN; dots],
            dabs: vec![Dab::default(); dots],
        }
    }

    /// Draws a triangle. Places are in pixels from the top left corner, and z
    /// grows towards the viewer. `paint` is told how much of each corner there
    /// is at a spot, and leaves a hole by returning nothing.
    pub fn triangle(&mut self, places: [Vec3; 3], paint: impl Fn([f32; 3]) -> Option<Dab>) {
        let dots = self.side * self.fine;
        let scale = vec3(self.fine as f32, self.fine as f32, 1.0);
        let [a, b, c] = places.map(|place| place * scale);
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area.abs() < 1e-6 {
            return;
        }
        let (low, high) = (a.min(b).min(c), a.max(b).max(c));
        let range = |low: f32, high: f32| {
            let from = (low - 0.5).ceil().max(0.0) as usize;
            let to = ((high - 0.5).floor() + 1.0).clamp(0.0, dots as f32) as usize;
            from..to
        };
        for y in range(low.y, high.y) {
            for x in range(low.x, high.x) {
                let p = vec3(x as f32 + 0.5, y as f32 + 0.5, 0.0);
                let part = |from: Vec3, to: Vec3| {
                    ((to.x - from.x) * (p.y - from.y) - (to.y - from.y) * (p.x - from.x)) / area
                };
                let shares = [part(b, c), part(c, a), part(a, b)];
                if shares.iter().any(|&share| share < 0.0) {
                    continue;
                }
                let depth = shares[0] * a.z + shares[1] * b.z + shares[2] * c.z;
                let at = y * dots + x;
                if depth > self.nearest[at]
                    && let Some(dab) = paint(shares)
                {
                    self.nearest[at] = depth;
                    self.dabs[at] = dab;
                }
            }
        }
    }

    /// The finished picture as two images: colours with how much of each pixel
    /// is covered in alpha, and normals in red and green with the two other
    /// numbers in blue and alpha.
    pub fn finish(self) -> [Image; 2] {
        let dots = self.side * self.fine;
        let each = 1.0 / (self.fine * self.fine) as f32;
        let mut covered = vec![0.0_f32; self.side * self.side];
        let mut sums = vec![Dab::default(); self.side * self.side];
        for (index, (dab, depth)) in self.dabs.iter().zip(&self.nearest).enumerate() {
            if *depth == f32::MIN {
                continue;
            }
            let (x, y) = (index % dots / self.fine, index / dots / self.fine);
            let sum = &mut sums[y * self.side + x];
            covered[y * self.side + x] += each;
            sum.colour += dab.colour * each;
            sum.normal += dab.normal * each;
            for (sum, more) in sum.more.iter_mut().zip(dab.more) {
                *sum += more * each;
            }
        }
        let filled = spread(&sums, &covered, self.side);
        let image = |pixels: Vec<[u8; 4]>| Image {
            width: self.side as u32,
            height: self.side as u32,
            pixels,
        };
        let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let colours = filled.iter().zip(&covered).map(|(dab, &covered)| {
            let [r, g, b] = dab.colour.to_array().map(srgb);
            [r, g, b, byte(covered)]
        });
        let colours = image(colours.collect());
        let normals = filled.iter().map(|dab| {
            let normal = dab.normal.normalize_or(Vec3::Z) * 0.5 + 0.5;
            [
                byte(normal.x),
                byte(normal.y),
                byte(dab.more[0]),
                byte(dab.more[1]),
            ]
        });
        [colours, image(normals.collect())]
    }
}

/// Turns sums into averages, and carries them on into empty pixels. Otherwise
/// leaves would get dark rims when the picture is drawn smaller.
fn spread(sums: &[Dab], covered: &[f32], side: usize) -> Vec<Dab> {
    let average = |sum: &Dab, weight: f32| Dab {
        colour: sum.colour / weight,
        normal: sum.normal / weight,
        more: sum.more.map(|more| more / weight),
    };
    let coarser = (side > 1).then(|| {
        let half = side / 2;
        let mut smaller = vec![Dab::default(); half * half];
        let mut weights = vec![0.0; half * half];
        for (index, (sum, weight)) in sums.iter().zip(covered).enumerate() {
            let (x, y) = (
                (index % side / 2).min(half - 1),
                (index / side / 2).min(half - 1),
            );
            let to = &mut smaller[y * half + x];
            to.colour += sum.colour;
            to.normal += sum.normal;
            for (to, more) in to.more.iter_mut().zip(sum.more) {
                *to += more;
            }
            weights[y * half + x] += weight;
        }
        (spread(&smaller, &weights, half), half)
    });
    let fill = |index: usize| match &coarser {
        Some((coarser, half)) => {
            let (x, y) = (
                (index % side / 2).min(half - 1),
                (index / side / 2).min(half - 1),
            );
            coarser[y * half + x]
        }
        None => Dab {
            normal: Vec3::Z,
            ..Default::default()
        },
    };
    sums.iter()
        .zip(covered)
        .enumerate()
        .map(|(index, (sum, &weight))| {
            if weight > 1e-4 {
                average(sum, weight)
            } else {
                fill(index)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dab(red: f32) -> Dab {
        Dab {
            colour: vec3(red, 0.0, 0.0),
            normal: Vec3::Z,
            more: [0.0; 2],
        }
    }

    #[test]
    fn nearer_triangles_cover_others_and_holes_stay_open() {
        let mut canvas = Canvas::new(8, 2);
        let square = |z: f32| {
            let corner = |x: f32, y: f32| vec3(x, y, z);
            [
                [corner(0.0, 0.0), corner(8.0, 0.0), corner(0.0, 8.0)],
                [corner(8.0, 0.0), corner(8.0, 8.0), corner(0.0, 8.0)],
            ]
        };
        for half in square(1.0) {
            canvas.triangle(half, |_| Some(dab(1.0)));
        }
        for half in square(0.0) {
            canvas.triangle(half, |_| Some(dab(0.2)));
        }
        for half in square(2.0) {
            canvas.triangle(half, |_| None);
        }
        let [colours, normals] = canvas.finish();
        assert!(
            colours
                .pixels
                .iter()
                .all(|pixel| *pixel == [255, 0, 0, 255])
        );
        assert_eq!(normals.pixels[0][..2], [128, 128]);
    }

    #[test]
    fn empty_pixels_take_on_the_colour_around_them() {
        let mut canvas = Canvas::new(8, 1);
        let corner = [
            vec3(0.0, 0.0, 0.0),
            vec3(4.0, 0.0, 0.0),
            vec3(0.0, 4.0, 0.0),
        ];
        canvas.triangle(corner, |_| Some(dab(0.5)));
        let [colours, _] = canvas.finish();
        let last = colours.pixels[63];
        assert_eq!((last[0], last[3]), (srgb(0.5), 0));
    }
}
