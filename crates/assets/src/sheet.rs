//! Pictures of a plant from all sides. Far away they stand in for it, so a tree
//! costs two triangles instead of thousands ("Octahedral Impostors", Ryan
//! Brucks, 2018).

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use glam::{Vec3, vec2, vec3};

use crate::Image;
use crate::image::{linear, srgb};
use crate::mesh::{Corner, Mesh};
use crate::paint::{Canvas, Dab};

/// Pictures along each side of a sheet. Matches plants.wgsl.
pub const VIEWS: usize = 8;

pub struct Sheet {
    /// Colours with holes in alpha, and normals as the viewer sees them, with
    /// how much sky a spot sees in blue and how much light shines through it in
    /// alpha.
    pub images: [Image; 2],
    /// The ball that is in every picture.
    pub centre: Vec3,
    pub radius: f32,
}

/// Where the viewer of a picture stands. `x` and `y` go from -1 to 1 and cover
/// the upper half of all directions. Matches plants.wgsl.
pub fn direction(x: f32, y: f32) -> Vec3 {
    let (east, south) = (0.5 * (x + y), 0.5 * (y - x));
    vec3(east, 1.0 - east.abs() - south.abs(), south).normalize()
}

/// What is right and up in a picture seen from a direction.
pub fn axes(direction: Vec3) -> (Vec3, Vec3) {
    let right = Vec3::Y.cross(direction).normalize_or(Vec3::X);
    (right, direction.cross(right))
}

/// `textures` are the colours of each layer, with holes in alpha. Small versions will do.
pub fn sheet(mesh: &Mesh, textures: &[Image], side: usize) -> Sheet {
    let (low, high) = mesh.bounds();
    let centre = 0.5 * (low + high);
    let places = mesh.corners.iter();
    let radius = places.fold(0.0_f32, |far, it| far.max(it.position.distance(centre)));
    let view = side / VIEWS;
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    let cores = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..cores.saturating_sub(2).max(1) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    if index >= VIEWS * VIEWS {
                        break;
                    }
                    let part = |at: usize| at as f32 / (VIEWS - 1) as f32 * 2.0 - 1.0;
                    let from = direction(part(index % VIEWS), part(index / VIEWS));
                    let drawn = picture(mesh, textures, (centre, radius), from, view);
                    done.lock()
                        .expect("no other thread panics")
                        .push((index, drawn));
                }
            });
        }
    });

    let blank = Image {
        width: side as u32,
        height: side as u32,
        pixels: vec![[0; 4]; side * side],
    };
    let mut images = [blank.clone(), blank];
    for (index, drawn) in done.into_inner().expect("no thread panicked") {
        let (left, top) = (index % VIEWS * view, index / VIEWS * view);
        for (sheet, drawn) in images.iter_mut().zip(&drawn) {
            for (y, row) in drawn.pixels.chunks(view).enumerate() {
                let start = (top + y) * side + left;
                sheet.pixels[start..start + view].copy_from_slice(row);
            }
        }
    }
    Sheet {
        images,
        centre,
        radius,
    }
}

/// A small picture of something for the interface, lit from the upper left.
pub fn portrait(mesh: &Mesh, textures: &[Image], side: usize) -> Image {
    let (low, high) = mesh.bounds();
    let centre = 0.5 * (low + high);
    let places = mesh.corners.iter();
    let radius = places.fold(1e-3_f32, |far, it| far.max(it.position.distance(centre)));
    let from = vec3(0.55, 0.35, 0.75).normalize();
    let [mut colours, normals] = picture(mesh, textures, (centre, radius), from, side);
    let sun = vec3(-0.5, 0.65, 0.6).normalize();
    for (pixel, normal) in colours.pixels.iter_mut().zip(&normals.pixels) {
        let [x, y] = [normal[0], normal[1]].map(|part| f32::from(part) / 127.5 - 1.0);
        let normal = vec3(x, y, (1.0 - x * x - y * y).max(0.0).sqrt());
        let light = 0.9 + 2.2 * normal.dot(sun).max(0.0);
        for channel in &mut pixel[..3] {
            *channel = srgb(linear(*channel) * light);
        }
    }
    colours
}

fn picture(
    mesh: &Mesh,
    textures: &[Image],
    (centre, radius): (Vec3, f32),
    from: Vec3,
    side: usize,
) -> [Image; 2] {
    let mut canvas = Canvas::new(side, 3);
    let (right, up) = axes(from);
    // A margin keeps neighbours from leaking into each other.
    let scale = (0.5 * side as f32 - 2.0) / radius;
    let middle = 0.5 * side as f32;
    let place = |corner: &Corner| {
        let offset = corner.position - centre;
        vec3(
            middle + offset.dot(right) * scale,
            middle - offset.dot(up) * scale,
            offset.dot(from),
        )
    };
    for (indices, holes) in [(&mesh.solid, false), (&mesh.cutout, true)] {
        for triangle in indices.chunks(3) {
            let corners = [0, 1, 2].map(|i| &mesh.corners[triangle[i] as usize]);
            let texture = &textures[usize::from(corners[0].skin.layer)];
            canvas.triangle(corners.map(place), |shares| {
                let blend = |value: &dyn Fn(&Corner) -> Vec3| {
                    (0..3).map(|i| value(corners[i]) * shares[i]).sum::<Vec3>()
                };
                let uv = blend(&|it| it.uv.extend(0.0));
                let texel = texel(texture, uv);
                if holes && texel[3] < 110 {
                    return None;
                }
                let light = vec3(linear(texel[0]), linear(texel[1]), linear(texel[2]));
                let normal = blend(&|it| it.normal).normalize_or(from);
                // Both sides of a leaf are the same.
                let normal = if normal.dot(from) < 0.0 {
                    -normal
                } else {
                    normal
                };
                let rest = blend(&|it| vec3(it.open, it.skin.glow, 0.0));
                Some(Dab {
                    colour: 2.0 * light * blend(&|it| it.colour),
                    normal: vec3(normal.dot(right), normal.dot(up), normal.dot(from)),
                    more: [rest.x, rest.y],
                })
            });
        }
    }
    let [mut colours, normals] = canvas.finish();
    // Narrow leaves cover only parts of pixels. Without help they would vanish.
    for pixel in &mut colours.pixels {
        pixel[3] = (u32::from(pixel[3]) * 17 / 10).min(255) as u8;
    }
    [colours, normals]
}

fn texel(image: &Image, uv: Vec3) -> [u8; 4] {
    let at = vec2(uv.x.rem_euclid(1.0), uv.y.rem_euclid(1.0));
    let x = ((at.x * image.width as f32) as u32).min(image.width - 1);
    let y = ((at.y * image.height as f32) as u32).min(image.height - 1);
    image.pixels[(y * image.width + x) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_cover_the_upper_half_of_all_directions() {
        assert!(direction(0.0, 0.0).abs_diff_eq(Vec3::Y, 1e-6));
        for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (1.0, 0.0), (0.3, -1.0)] {
            let from = direction(x, y);
            assert!(from.y.abs() < 1e-6, "{from} is at the horizon");
        }
        for (x, y) in [(0.0, 0.0), (0.4, -0.2), (1.0, 1.0)] {
            let from = direction(x, y);
            let (right, up) = axes(from);
            assert!(right.cross(up).abs_diff_eq(from, 1e-5));
            assert!(up.y >= -1e-6 && right.y.abs() < 1e-6);
        }
    }
}
