//! Drawings of a finished car from all sides, with each part in a colour of its own, to
//! see what became of its model. Lines show the boxes that stand for it in crashes. Other
//! drawings show it about as the game does.

use glam::{Vec2, Vec3, Vec4, vec2, vec3};

use super::{SIDE, Size};
use crate::cars::{Corner, Model, NO_PICTURE, Part, Role, stuff};
use crate::{Image, linear, srgb};

/// Pixels to a metre, unless `CARS_SCALE` says how many.
const SCALE: f32 = 210.0;

/// Where one looks from, and which way is to the right in the drawing.
struct View {
    from: Vec3,
    right: Vec3,
    /// Its middle in the whole drawing, in metres.
    at: Vec2,
    shows: fn(&Part) -> bool,
}

/// From its left, its right, above, ahead and behind, then from its left without the
/// doors there, and those doors from within.
pub fn of(model: &Model, size: &Size) -> Image {
    let (low, high) = model.bounds();
    let whole = high - low + 0.2;
    let (long, tall, wide) = (whole.z, whole.y, whole.x);
    let all = |_: &Part| true;
    let views = [
        View { from: Vec3::X, right: Vec3::NEG_Z, at: vec2(0.5 * long, 0.5 * tall), shows: all },
        View { from: Vec3::NEG_X, right: Vec3::Z, at: vec2(1.5 * long, 0.5 * tall), shows: all },
        View { from: Vec3::Y, right: Vec3::NEG_Z, at: vec2(0.5 * long, tall + 0.5 * wide), shows: all },
        View { from: Vec3::Z, right: Vec3::X, at: vec2(long + 0.5 * wide, tall + 0.5 * wide), shows: all },
        View { from: Vec3::NEG_Z, right: Vec3::NEG_X, at: vec2(long + 1.5 * wide, tall + 0.5 * wide), shows: all },
        View {
            from: Vec3::X,
            right: Vec3::NEG_Z,
            at: vec2(0.5 * long, tall + wide + 0.5 * tall),
            shows: |it| !(it.middle().x > 0.3 && matches!(it.role, Role::Door | Role::Pane)),
        },
        View {
            from: Vec3::NEG_X,
            right: Vec3::Z,
            at: vec2(1.5 * long, tall + wide + 0.5 * tall),
            shows: |it| it.middle().x > 0.3 && it.role == Role::Door,
        },
    ];
    let across = (2.0 * long).max(long + 2.0 * wide);
    let mut sheet = Sheet::new(vec2(across, 2.0 * tall + wide));
    let middle = 0.5 * (low + high);
    for view in &views {
        let up = view.from.cross(view.right);
        let place = |at: Vec3| {
            let at = at - middle;
            (vec2(at.dot(view.right), -at.dot(up)) + view.at, at.dot(view.from))
        };
        for part in model.parts.iter().filter(|it| it.role != Role::Lid && (view.shows)(it)) {
            for it in model.indices[part.first as usize..][..part.count as usize].chunks_exact(3) {
                let corners = [0, 1, 2].map(|corner| &model.corners[it[corner] as usize]);
                let points = corners.map(|it| Vec3::from(it.position));
                let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or_zero();
                let light = 0.45 + 0.55 * normal.dot((view.from + 0.4 * up + 0.3 * view.right).normalize()).abs();
                let stuff = corners[0].look[0];
                let shade = colour(part, stuff).map(|it| (f32::from(it) * light) as u8);
                sheet.triangle(points.map(place), if stuff == stuff::GLASS { 0.5 } else if stuff == stuff::WHIRL { 0.1 } else { 1.0 }, |_| shade);
            }
        }
        for (at, half) in [(Vec3::ZERO, size.body), (size.cabin_at, size.cabin)] {
            let corner = |x: f32, y: f32, z: f32| place(at + half * vec3(x, y, z)).0;
            for (a, b) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                sheet.line(corner(-1.0, a, b), corner(1.0, a, b));
                sheet.line(corner(a, -1.0, b), corner(a, 1.0, b));
                sheet.line(corner(a, b, -1.0), corner(a, b, 1.0));
            }
        }
    }
    sheet.image
}

/// What a car looks like with all of its pictures: from its front and its back, straight
/// and from a corner. The light and the shine are only roughly those of the game.
pub fn seen(model: &Model, pages: &[&Image]) -> Image {
    let (low, high) = model.bounds();
    let (middle, size) = (0.5 * (low + high), high - low);
    let far = 1.35 * size.z.max(3.2);
    let wide = 0.98 * size.z.max(2.0 * size.x);
    let (tall, flat) = (0.48 * size.z + 0.72 * size.y, 1.25 * size.y + 0.1);
    let mut sheet = Sheet::new(vec2(2.0 * wide + 0.1, tall + flat));
    let views = [
        (vec3(0.62, 0.36, 0.80), true, vec2(0.5 * wide, 0.5 * tall)),
        (vec3(-0.62, 0.36, -0.80), true, vec2(1.5 * wide + 0.1, 0.5 * tall)),
        (Vec3::Z, false, vec2(0.5 * wide, tall + 0.5 * flat)),
        (Vec3::NEG_Z, false, vec2(1.5 * wide + 0.1, tall + 0.5 * flat)),
    ];
    let sun = vec3(0.35, 0.80, 0.48).normalize();
    for (from, deep, at) in views {
        let from = from.normalize();
        let right = Vec3::Y.cross(from).normalize();
        let up = from.cross(right);
        let place = |it: Vec3| {
            let it = it - middle;
            let (near, flat) = (it.dot(from), vec2(it.dot(right), -it.dot(up)));
            (flat * if deep { far / (far - near) } else { 1.25 } + at, near)
        };
        // Glass comes last, since one sees through it.
        for glass in [false, true] {
            let seen = model.parts.iter().filter(|it| it.role != Role::Lid);
            for it in seen.flat_map(|it| model.indices[it.first as usize..][..it.count as usize].chunks_exact(3)) {
                let corners = [0, 1, 2].map(|corner| &model.corners[it[corner] as usize]);
                if matches!(corners[0].look[0], stuff::GLASS | stuff::WHIRL) != glass {
                    continue;
                }
                let points = corners.map(|it| Vec3::from(it.position));
                let normal = (points[1] - points[0]).cross(points[2] - points[0]);
                if normal.dot(from) < 0.0 && !glass {
                    continue;
                }
                sheet.triangle(points.map(place), if glass { 0.22 } else { 1.0 }, |shares| shine(corners, shares, pages, from, sun));
            }
        }
    }
    sheet.image
}

/// The colour of a surface in a light, somewhere between its corners.
fn shine(corners: [&Corner; 3], shares: [f32; 3], pages: &[&Image], from: Vec3, sun: Vec3) -> [u8; 3] {
    /// The paint of the car here, one that nothing else has.
    const RED: [u8; 3] = [172, 20, 26];
    let mix = |value: fn(&Corner) -> Vec4| (0..3).map(|it| value(corners[it]) * shares[it]).sum::<Vec4>();
    let normal = mix(|it| Vec4::from_array(it.normal.map(f32::from)) / 32_767.0);
    let open = normal.w;
    let normal = normal.truncate().normalize_or(Vec3::Y);
    let [r, g, b, page] = corners[0].tint;
    let mut colour = Vec3::from([r, g, b].map(linear));
    let mut paint = f32::from(u8::from(corners[0].look[0] == stuff::PAINT));
    if page != NO_PICTURE {
        let uv = mix(|it| vec2(it.uv[0].into(), it.uv[1].into()).extend(0.0).extend(0.0)) / 65_535.0 * (SIDE as f32 - 1.0);
        let [r, g, b, alpha] = pages[page as usize].pixels[uv.y as usize * SIDE as usize + uv.x as usize];
        colour *= Vec3::from([r, g, b].map(linear));
        paint *= f32::from(alpha) / 255.0;
    }
    colour *= Vec3::ONE.lerp(Vec3::from(RED.map(linear)), paint);
    let light = open * (0.30 + 0.25 * normal.y) + 0.75 * normal.dot(sun).max(0.0);
    let bright = (normal.dot((sun + from).normalize())).max(0.0).powi(60) * if paint > 0.5 { 0.5 } else { 0.12 };
    (colour * light + bright).to_array().map(srgb)
}

/// What is painted is bright, and all else on the same part is darker.
fn colour(part: &Part, stuff: u8) -> [u8; 3] {
    let own = match part.role {
        _ if stuff == stuff::HEAD => return [255, 255, 235],
        _ if stuff == stuff::TAIL => return [255, 40, 40],
        _ if stuff == stuff::BACK => return [200, 220, 255],
        _ if stuff == stuff::BLINK => return [255, 150, 0],
        _ if stuff == stuff::SIREN => return [60, 120, 255],
        Role::Body => [205, 205, 200],
        Role::Bonnet => [240, 150, 40],
        Role::Boot | Role::Flap => [180, 95, 230],
        Role::FrontBumper => [235, 215, 60],
        Role::BackBumper => [50, 190, 180],
        Role::Mirror => [235, 60, 90],
        Role::Pane => return [130, 190, 240],
        Role::Lamp => [240, 240, 240],
        Role::Door if part.middle().z > 0.0 => [90, 205, 90],
        Role::Door => [80, 120, 240],
        Role::Wheel(_) => return [80, 74, 70],
        Role::SteeringWheel => return [255, 0, 255],
        Role::Motor | Role::Rotor => [240, 150, 40],
        Role::Lid => return [0; 3],
    };
    if stuff == stuff::PAINT { own } else { own.map(|it| (u16::from(it) * 2 / 5) as u8) }
}

struct Sheet {
    scale: f32,
    image: Image,
    near: Vec<f32>,
}

impl Sheet {
    fn new(size: Vec2) -> Self {
        let scale = std::env::var("CARS_SCALE").ok().and_then(|it| it.parse().ok()).unwrap_or(SCALE);
        let [width, height] = (size * scale).ceil().to_array().map(|it| it as u32);
        let count = (width * height) as usize;
        Self { scale, image: Image { width, height, pixels: vec![[24, 25, 28, 255]; count] }, near: vec![f32::MIN; count] }
    }

    /// Fills a triangle, whose corners lie so far to the right and down, and so close. It
    /// gets its colour from how much each of them has to say at a place, and covers this
    /// much of what lies behind it.
    fn triangle(&mut self, corners: [(Vec2, f32); 3], covers: f32, colour: impl Fn([f32; 3]) -> [u8; 3]) {
        let [a, b, c] = corners.map(|it| it.0 * self.scale);
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-6 {
            return;
        }
        let most = vec2(self.image.width as f32 - 1.0, self.image.height as f32 - 1.0);
        let low = a.min(b).min(c).floor().max(Vec2::ZERO);
        let high = a.max(b).max(c).ceil().min(most);
        for y in low.y as u32..=high.y.max(0.0) as u32 {
            for x in low.x as u32..=high.x.max(0.0) as u32 {
                let at = vec2(x as f32 + 0.5, y as f32 + 0.5);
                let shares = [(b - at).perp_dot(c - at), (c - at).perp_dot(a - at), (a - at).perp_dot(b - at)].map(|it| it / area);
                if shares.iter().any(|&it| it < 0.0) {
                    continue;
                }
                let near = (0..3).map(|it| corners[it].1 * shares[it]).sum::<f32>();
                let index = (y * self.image.width + x) as usize;
                if near > self.near[index] {
                    // One can see something behind glass that comes later.
                    if covers == 1.0 {
                        self.near[index] = near;
                    }
                    let (new, old) = (colour(shares), self.image.pixels[index]);
                    let [r, g, b] = [0, 1, 2].map(|it| (f32::from(old[it]) * (1.0 - covers) + f32::from(new[it]) * covers) as u8);
                    self.image.pixels[index] = [r, g, b, 255];
                }
            }
        }
    }

    fn line(&mut self, from: Vec2, to: Vec2) {
        let steps = (from.distance(to) * self.scale).ceil().max(1.0) as usize;
        for step in 0..=steps {
            let at = from.lerp(to, step as f32 / steps as f32) * self.scale;
            let (x, y) = (at.x as u32, at.y as u32);
            if at.min_element() >= 0.0 && x < self.image.width && y < self.image.height {
                self.image.pixels[(y * self.image.width + x) as usize] = [255, 255, 255, 255];
            }
        }
    }
}
