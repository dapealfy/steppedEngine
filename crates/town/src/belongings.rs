//! What is left of the boys in the boot of Bobby's car: the tags on their bags, and a school
//! certificate in a plastic bag. As with everything that is held, x runs to the left of whoever
//! reads it, y up, and the writing looks along z.

use glam::{Vec2, Vec3, vec2, vec3};

use crate::lettering::Hand;
use crate::mesh::{Detail, Kit, Mesh, Paint, look};

const CARD: Paint = Paint::new(look::PAINT, [222, 208, 178]).with([14, 0, 0]).aged(0.0);
const PAPER: Paint = Paint::new(look::PAINT, [238, 233, 216]).with([18, 0, 0]).aged(0.0);

fn paint(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).with([gloss, 0, 0]).aged(0.0)
}

fn kit(mesh: &mut Mesh) -> Kit<'_> {
    Kit::new(mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0))
}

/// An area from there to there, `up` in front of everything's origin.
fn area(kit: &mut Kit<'_>, [x0, y0, x1, y1]: [f32; 4], up: f32, paint: Paint) {
    kit.face([vec3(-x0, y0, up), vec3(-x1, y0, up), vec3(-x1, y1, up), vec3(-x0, y1, up)], Vec3::Z, 1.0, paint);
}

/// A line of writing around its middle, whose z is how far it lies in front of everything's origin.
fn line(kit: &mut Kit<'_>, hand: Hand, text: &str, size: [f32; 2], middle: Vec3, tilt: f32, colour: [u8; 3]) {
    let turn = Vec2::from_angle(tilt);
    let at = |it: Vec2| {
        let it = middle.truncate() + turn.rotate(it);
        vec3(-it.x, it.y, middle.z)
    };
    kit.centred(hand, text, size, &at, Vec3::Z, paint(colour, 20));
}

/// A tag of cardboard with a name in felt pen, 9 cm wide, and the string that it hung by.
pub fn name_tag(name: &str) -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let (wide, high, thick) = (0.046, 0.0255, 0.0005);
    // Its left end is cut off at both corners, and there is the hole.
    let rim: Vec<Vec3> = [(-wide, -0.5 * high), (-0.78 * wide, -high), (wide, -high), (wide, high), (-0.78 * wide, high), (-wide, 0.5 * high)]
        .map(|(x, y)| vec3(-x, y, thick))
        .to_vec();
    kit.fan(&rim, Vec3::Z, 1.0, CARD);
    let back: Vec<Vec3> = rim.iter().rev().map(|it| it.with_z(-thick)).collect();
    kit.fan(&back, Vec3::NEG_Z, 0.6, CARD.shaded(0.8));
    let hole = vec2(-0.84 * wide, 0.0);
    let round = |radius: f32, up: f32| -> Vec<Vec3> {
        (0..14).map(|it| hole + Vec2::from_angle(it as f32 / 14.0 * std::f32::consts::TAU) * radius).map(|it| vec3(-it.x, it.y, up)).collect()
    };
    kit.fan(&round(0.0046, thick + 0.0001), Vec3::Z, 1.0, paint([168, 92, 60], 30));
    kit.fan(&round(0.0019, thick + 0.0002), Vec3::Z, 1.0, paint([28, 24, 22], 10));
    let string = [vec3(-hole.x, 0.0, 0.001), vec3(-hole.x + 0.018, 0.006, 0.003), vec3(-hole.x + 0.037, -0.004, 0.0015), vec3(-hole.x + 0.058, 0.007, -0.002)];
    kit.tube(&string, &[0.0009; 4], 5, paint([214, 206, 186], 10));
    line(&mut kit, Hand::Marker, name, [0.032, 0.070], vec3(0.09 * wide, -0.0108, thick + 0.0002), 0.02, [26, 28, 40]);
    mesh
}

/// The paper that says somebody has finished school: 21 cm wide, with his picture, in a thin
/// plastic bag, because rain falls on everybody.
pub fn certificate() -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let half = vec2(0.105, 0.1485);
    // The bag reaches out below the paper on every side, crumpled.
    let bag = Paint::new(look::PAINT, [206, 214, 218]).aged(0.05).with([150, 0, 0]);
    let edge = |x: f32, y: f32, luck: f32| {
        let crumple = 0.004 * (luck * 2.7).sin() + 0.003 * (luck * 5.9 + 1.0).sin();
        vec3(-(x + x.signum() * crumple), y + y.signum() * crumple, -0.002 + 0.003 * (luck * 3.3).sin())
    };
    let outer = half + vec2(0.020, 0.024);
    let mut rim = Vec::new();
    for step in 0..32 {
        let along = (step % 8) as f32 / 8.0 * 2.0 - 1.0;
        let (x, y) = match step / 8 {
            0 => (outer.x * along, -outer.y),
            1 => (outer.x, outer.y * along),
            2 => (-outer.x * along, outer.y),
            _ => (-outer.x, -outer.y * along),
        };
        rim.push(edge(x, y, step as f32));
    }
    kit.fan(&rim, Vec3::Z, 1.0, bag);
    // Its two handles.
    for side in [-0.052_f32, 0.052] {
        let foot = outer.y - 0.004;
        let handle = [vec3(side - 0.018, foot, -0.001), vec3(side - 0.015, foot + 0.045, 0.004), vec3(side + 0.004, foot + 0.062, 0.002), vec3(side + 0.019, foot + 0.040, 0.0), vec3(side + 0.020, foot, -0.001)];
        kit.tube(&handle, &[0.005, 0.0035, 0.003, 0.0035, 0.005], 6, bag);
    }
    let up = 0.0012;
    area(&mut kit, [-half.x, -half.y, half.x, half.y], up, PAPER);
    // It has been folded once, and opened again very often.
    area(&mut kit, [-half.x, -0.0007, half.x, 0.0007], up + 0.0001, PAPER.shaded(0.82));
    // The border: two lines around everything.
    let green = [38, 96, 70];
    for (inset, wide) in [(0.0075, 0.0024), (0.0125, 0.0008)] {
        let (x, y) = (half.x - inset, half.y - inset);
        for it in [[-x, y - wide, x, y], [-x, -y, x, -y + wide], [-x, -y, -x + wide, y], [x - wide, -y, x, y]] {
            area(&mut kit, it, up + 0.0002, paint(green, 24));
        }
    }
    let print = up + 0.0003;
    let ink = [34, 34, 38];
    line(&mut kit, Hand::Heavy, "IJAZAH", [0.034, 0.12], vec3(0.0, 0.093, print), 0.0, green);
    line(&mut kit, Hand::Print, "SEKOLAH MENENGAH KEJURUAN", [0.0092, 0.15], vec3(0.0, 0.078, print), 0.0, ink);
    line(&mut kit, Hand::Print, "dengan ini menyatakan bahwa", [0.0078, 0.15], vec3(0.0, 0.056, print), 0.0, [96, 96, 100]);
    line(&mut kit, Hand::Brush, "Dika", [0.050, 0.12], vec3(0.0, 0.018, print), 0.015, [22, 32, 92]);
    line(&mut kit, Hand::Print, "LULUS", [0.018, 0.08], vec3(0.0, -0.022, print), 0.0, ink);
    for (row, wide) in [(-0.034, 0.066), (-0.0415, 0.071), (-0.049, 0.052)] {
        area(&mut kit, [-wide, row, wide, row + 0.0022], print, paint([168, 166, 158], 14));
    }
    // His picture on red, as passport photographs are: the shirt of the school, a neck and a face.
    let photo = vec2(-0.052, -0.096);
    area(&mut kit, [photo.x - 0.0215, photo.y - 0.0285, photo.x + 0.0215, photo.y + 0.0285], print, paint([244, 242, 236], 120));
    area(&mut kit, [photo.x - 0.0195, photo.y - 0.0265, photo.x + 0.0195, photo.y + 0.0265], print + 0.0001, paint([156, 34, 36], 150));
    let oval = |middle: Vec2, radii: Vec2, up: f32| -> Vec<Vec3> {
        (0..20).map(|it| middle + Vec2::from_angle(it as f32 / 20.0 * std::f32::consts::TAU) * radii).map(|it| vec3(-it.x, it.y, up)).collect()
    };
    let shirt = [(-0.0170, -0.0265), (0.0170, -0.0265), (0.0155, -0.0170), (0.0058, -0.0118), (-0.0058, -0.0118), (-0.0155, -0.0170)];
    let shirt: Vec<Vec3> = shirt.iter().map(|&(x, y)| vec3(-(photo.x + x), photo.y + y, print + 0.0002)).collect();
    kit.fan(&shirt, Vec3::Z, 1.0, paint([232, 234, 238], 60));
    let skin = [150, 100, 70];
    area(&mut kit, [photo.x - 0.0036, photo.y - 0.0150, photo.x + 0.0036, photo.y - 0.004], print + 0.0003, paint([132, 86, 60], 60));
    kit.fan(&oval(photo + vec2(0.0, 0.0075), vec2(0.0090, 0.0112), print + 0.0003), Vec3::Z, 1.0, paint([20, 17, 17], 90));
    kit.fan(&oval(photo + vec2(0.0, 0.0028), vec2(0.0078, 0.0106), print + 0.0004), Vec3::Z, 1.0, paint(skin, 60));
    for side in [-0.0030, 0.0030] {
        kit.fan(&oval(photo + vec2(side, 0.0044), vec2(0.0013, 0.0008), print + 0.0005), Vec3::Z, 1.0, paint([24, 18, 18], 90));
        area(&mut kit, [photo.x + side - 0.0018, photo.y + 0.0062, photo.x + side + 0.0018, photo.y + 0.0069], print + 0.0005, paint([30, 22, 20], 60));
    }
    area(&mut kit, [photo.x - 0.0024, photo.y - 0.0034, photo.x + 0.0024, photo.y - 0.0027], print + 0.0005, paint([104, 58, 48], 60));
    // Half on the picture, as it has to be, the stamp, and beside it somebody has signed.
    let stamp = photo + vec2(0.030, -0.006);
    for (radius, wide) in [(0.0165, 0.0013), (0.0118, 0.0007)] {
        for step in 0..28 {
            let ray = |it: i32, radius: f32| stamp + Vec2::from_angle(it as f32 / 28.0 * std::f32::consts::TAU) * radius;
            let corner = |it: Vec2| vec3(-it.x, it.y, print + 0.0007);
            let ring = [ray(step, radius - wide), ray(step, radius), ray(step + 1, radius), ray(step + 1, radius - wide)].map(corner);
            kit.face(ring, Vec3::Z, 1.0, paint([74, 62, 146], 20));
        }
    }
    line(&mut kit, Hand::Heavy, "SMK", [0.0080, 0.018], (stamp - vec2(0.0, 0.0028)).extend(print + 0.0007), 0.22, [74, 62, 146]);
    line(&mut kit, Hand::Print, "Kepala Sekolah", [0.0072, 0.05], vec3(0.056, -0.073, print), 0.0, ink);
    line(&mut kit, Hand::Brush, "Suwarni", [0.018, 0.05], vec3(0.056, -0.106, print), 0.10, [24, 38, 116]);
    area(&mut kit, [0.032, -0.1125, 0.080, -0.1118], print, paint(ink, 14));
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_carries_its_name_and_a_certificate_is_a_sheet() {
        let tags = ["YOSEP", "ADI", "MARTEN"].map(name_tag);
        for tag in &tags {
            let (low, high) = tag.bounds();
            assert!((high - low).y < 0.053 && (high - low).z < 0.01, "{low} {high}");
        }
        assert!(tags[0].corners != tags[2].corners);
        let (low, high) = certificate().bounds();
        assert!((0.24..0.27).contains(&(high - low).x) && (0.34..0.44).contains(&(high - low).y), "{low} {high}");
    }
}
