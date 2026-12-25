//! What Rafael and Lex need for their first night in the old cinema: a poster that Lex has
//! painted with a brush, a bucket of paste, two loudspeakers from the pawnshop, the desk that
//! Lex plays at, strings of lamps across the hall, two iced coffees, and the cups that are left
//! in the morning. Like the papers they are meshes of their own that the story moves about.
//!
//! Each is built as it is held or as it stands: x to the left of whoever looks at it, y up, and
//! its front looks along z. What stands has its origin in the middle of its foot.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::cinema::hooks;
use crate::dice::Dice;
use crate::lettering::Hand;
use crate::mesh::{Detail, Kit, Mesh, Paint, look};

const fn plain(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).aged(0.0).with([gloss, 0, 0])
}

fn kit(mesh: &mut Mesh) -> Kit<'_> {
    Kit::new(mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0))
}

/// Something that shines as far as `share` says, and is dull glass or plastic without current.
fn lit(colour: [u8; 3], share: f32) -> Paint {
    if share > 0.0 { Paint::new(look::LAMP, colour).aged(0.0).with([1, 0, 0]).shaded(share.min(1.0)) } else { plain(colour.map(|it| it / 3 + 40), 160) }
}

/// A round face that looks along z, around a place.
fn round(kit: &mut Kit<'_>, middle: Vec3, radius: f32, paint: Paint) {
    let rim: Vec<Vec3> = (0..20).map(|it| Vec2::from_angle(TAU * it as f32 / 20.0) * radius).map(|it| middle + vec3(it.x, it.y, 0.0)).collect();
    kit.fan(&rim, Vec3::Z, 1.0, paint);
}

/// How wide and how high the poster is.
pub const POSTER: Vec2 = vec2(0.42, 0.60);

/// The poster for the first night: MALAM INI, which is "tonight", where, who plays, and what it
/// costs. Its middle is the origin, and it is as thin as paper with paste behind it.
pub fn poster() -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let half = 0.5 * POSTER;
    let paper = plain([238, 214, 92], 8);
    let sheet = |z: f32| [vec3(half.x, -half.y, z), vec3(-half.x, -half.y, z), vec3(-half.x, half.y, z), vec3(half.x, half.y, z)];
    kit.face(sheet(0.0), Vec3::Z, 1.0, paper);
    let back = sheet(-0.001);
    kit.face([back[1], back[0], back[3], back[2]], Vec3::NEG_Z, 1.0, plain([206, 200, 184], 4));
    let red = plain([186, 34, 28], 30);
    let black = plain([26, 24, 26], 30);
    let mut line = |text: &str, size: f32, y: f32, paint: Paint| {
        kit.centred(Hand::Brush, text, [size, 0.37], &|it| vec3(-it.x, y + it.y, 0.0006), Vec3::Z, paint);
    };
    line("MALAM INI", 0.115, 0.165, red);
    line("BIOSKOP UTARA", 0.056, 0.070, black);
    line("DJ LEX", 0.150, -0.105, black);
    line("10K", 0.105, -0.245, red);
    // A sun, or a record, as he can draw one.
    let ring: Vec<Vec3> = (0..=24).map(|it| Vec2::from_angle(TAU * it as f32 / 24.0) * 0.022).map(|it| vec3(it.x, 0.262 + it.y, 0.0006)).collect();
    kit.tube(&ring, &[0.004], 4, red);
    mesh
}

/// Where a poster belongs on a wall, before it hangs there: four pale strips around its edge
/// that one sees in the dusk.
pub fn poster_outline() -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let (half, wide) = (0.5 * POSTER, 0.018);
    let pale = Paint::new(look::LAMP, [255, 232, 130]).aged(0.0).with([1, 0, 0]).shaded(0.75);
    for [x0, y0, x1, y1] in [[-half.x, -half.y, half.x, -half.y + wide], [-half.x, half.y - wide, half.x, half.y], [-half.x, -half.y, -half.x + wide, half.y], [half.x - wide, -half.y, half.x, half.y]] {
        kit.face([vec3(x1, y0, 0.0), vec3(x0, y0, 0.0), vec3(x0, y1, 0.0), vec3(x1, y1, 0.0)], Vec3::Z, 1.0, pale);
    }
    mesh
}

/// How wide, high and deep a loudspeaker is, and how high the handle on its top.
pub const LOUDSPEAKER: Vec3 = vec3(0.42, 0.70, 0.36);
pub const HANDLE: f32 = 0.74;

/// A loudspeaker as bands rent them: a black box with a large cone, a small one, and a handle.
pub fn loudspeaker() -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let half = 0.5 * LOUDSPEAKER;
    let felt = Paint::new(look::PAINT, [30, 30, 33]).aged(0.3).with([20, 0, 0]);
    kit.block(vec3(-half.x, 0.012, -half.z), vec3(half.x, LOUDSPEAKER.y, half.z), felt);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = vec3(x * (half.x - 0.04), 0.0, z * (half.z - 0.04));
        kit.block(at - vec3(0.025, 0.0, 0.025), at + vec3(0.025, 0.012, 0.025), plain([18, 18, 18], 60));
    }
    // Corners of metal, as on everything that travels.
    let steel = plain([150, 152, 156], 200);
    for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = vec3(x * half.x, 0.012 + y * (LOUDSPEAKER.y - 0.012), half.z);
        let low = at - vec3(0.5 * (x + 1.0) * 0.045, y * 0.045, 0.002);
        kit.block(low, low + vec3(0.045, 0.045, 0.004), steel);
    }
    let front = half.z + 0.001;
    let grey = plain([62, 62, 66], 40);
    let dark = plain([14, 14, 15], 90);
    for (y, size) in [(0.25, 0.155), (0.545, 0.062)] {
        round(&mut kit, vec3(0.0, y, front), size, grey);
        round(&mut kit, vec3(0.0, y, front + 0.001), 0.86 * size, dark);
        round(&mut kit, vec3(0.0, y, front + 0.002), 0.30 * size, grey);
    }
    kit.block(vec3(-0.05, 0.655, front - 0.001), vec3(0.05, 0.672, front + 0.001), steel);
    let top = LOUDSPEAKER.y;
    kit.tube(&[vec3(-0.07, top, 0.0), vec3(-0.06, HANDLE, 0.0), vec3(0.06, HANDLE, 0.0), vec3(0.07, top, 0.0)], &[0.008], 6, dark);
    mesh
}

/// How high the desk is, and how far it reaches to each side and to the front and the back.
pub const DESK: Vec3 = vec3(0.80, 0.90, 0.36);

/// The desk that Lex plays at: a table with a black cloth to the front, two record players and a
/// mixer between them. Whoever plays stands behind it and looks along z, as the cloth does. The
/// small lamps of the mixer are on as far as `share` says.
pub fn desk(share: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let wood = Paint::new(look::WOOD, [112, 78, 52]).aged(0.5);
    let cloth = Paint::new(look::CLOTH, [22, 22, 26]).aged(0.2);
    let Vec3 { x: wide, y: high, z: deep } = DESK;
    kit.block(vec3(-wide, high - 0.035, -deep), vec3(wide, high, deep), wood);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let at = vec3(x * (wide - 0.05), 0.0, z * (deep - 0.05));
        kit.block(at - vec3(0.025, 0.0, 0.025), at + vec3(0.025, high - 0.035, 0.025), wood.shaded(0.8));
    }
    // The cloth hangs over the front and a little over both sides.
    let over = 0.012;
    kit.block(vec3(-wide - over, 0.06, deep), vec3(wide + over, high + 0.004, deep + over), cloth);
    for side in [-1.0_f32, 1.0] {
        let x = side * (wide + 0.5 * over);
        kit.block(vec3(x - 0.5 * over, 0.42, -0.1), vec3(x + 0.5 * over, high + 0.004, deep), cloth);
    }
    let case = plain([34, 34, 38], 70);
    let steel = plain([176, 178, 182], 210);
    let vinyl = plain([12, 12, 13], 190);
    for side in [-1.0_f32, 1.0] {
        let middle = vec3(side * 0.50, high, -0.02);
        kit.block(middle - vec3(0.21, 0.0, 0.17), middle + vec3(0.21, 0.05, 0.17), case);
        let platter = middle + vec3(-0.03, 0.05, 0.0);
        kit.lathe(platter, &[(0.150, 0.0), (0.150, 0.012), (0.0, 0.012)], 28, steel);
        kit.lathe(platter + Vec3::Y * 0.012, &[(0.146, 0.0), (0.146, 0.003), (0.05, 0.003)], 28, vinyl);
        kit.lathe(platter + Vec3::Y * 0.012, &[(0.05, 0.003), (0.05, 0.0035), (0.0, 0.0035)], 16, plain(if side > 0.0 { [196, 62, 40] } else { [222, 178, 60] }, 60));
        // Its arm rests beside the record.
        let pivot = middle + vec3(0.165, 0.05, -0.12);
        kit.lathe(pivot, &[(0.018, 0.0), (0.018, 0.03), (0.0, 0.03)], 10, steel);
        kit.tube(&[pivot + Vec3::Y * 0.03, pivot + vec3(-0.01, 0.032, 0.20), pivot + vec3(-0.05, 0.022, 0.235)], &[0.004], 5, steel);
    }
    let mixer = vec3(0.0, high, -0.02);
    kit.block(mixer - vec3(0.13, 0.0, 0.16), mixer + vec3(0.13, 0.07, 0.16), case.shaded(1.3));
    for row in 0..4 {
        for column in 0..4 {
            let at = mixer + vec3(-0.09 + 0.06 * column as f32, 0.07, -0.12 + 0.05 * row as f32);
            kit.lathe(at, &[(0.011, 0.0), (0.009, 0.014), (0.0, 0.014)], 8, if row == 0 { plain([190, 44, 36], 120) } else { steel });
        }
    }
    for lamp in 0..6 {
        let at = mixer + vec3(-0.075 + 0.03 * lamp as f32, 0.0705, 0.115);
        let colour = if lamp < 4 { [70, 255, 110] } else { [255, 80, 50] };
        kit.face([at + vec3(0.008, 0.0, -0.006), at + vec3(-0.008, 0.0, -0.006), at + vec3(-0.008, 0.0, 0.006), at + vec3(0.008, 0.0, 0.006)], Vec3::Y, 1.0, lit(colour, share));
    }
    kit.block(mixer + vec3(-0.11, 0.07, 0.07), mixer + vec3(0.11, 0.072, 0.085), plain([18, 18, 18], 40));
    kit.block(mixer + vec3(-0.02, 0.072, 0.066), mixer + vec3(0.02, 0.088, 0.089), steel);
    mesh
}

/// How far a string of lamps hangs through in its middle, and how far one lamp is from the next.
const SAG: f32 = 0.85;
const APART: f32 = 0.62;

/// Strings of lamps from every hook on one wall of the hall to the one across. The origin is the
/// middle of the front of the cinema, and z leads into it, as for the house itself. They shine
/// as far as `share` says.
pub fn garland(share: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let all = hooks();
    let half = all.len() / 2;
    let cable = plain([24, 24, 24], 30);
    let colours = [[255, 214, 150], [255, 196, 120], [255, 222, 168], [255, 120, 70], [255, 214, 150], [120, 220, 255]];
    for string in 0..half {
        // Seen from the house, x runs to the right; seen from a thing, to the left.
        let [from, to] = [all[string], all[half + string]].map(|it| vec3(-it.x, it.y, it.z));
        let hangs = |share: f32| from.lerp(to, share) - Vec3::Y * SAG * 4.0 * share * (1.0 - share);
        let line: Vec<Vec3> = (0..=18).map(|it| hangs(it as f32 / 18.0)).collect();
        kit.tube(&line, &[0.005], 4, cable);
        let count = (from.distance(to) / APART) as usize;
        for lamp in 1..count {
            let at = hangs(lamp as f32 / count as f32) - Vec3::Y * 0.085;
            kit.block(at + vec3(-0.008, 0.055, -0.008), at + vec3(0.008, 0.085, 0.008), cable);
            let colour = colours[(lamp + 2 * string) % colours.len()];
            kit.lathe(at, &[(0.0, 0.0), (0.020, 0.006), (0.030, 0.028), (0.022, 0.050), (0.008, 0.058)], 6, lit(colour, share));
        }
    }
    mesh
}

/// A bucket of paste, and the wide brush that belongs to it, which is held like a pen: its
/// bristles are at its lower end.
pub fn bucket() -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let tin = plain([118, 132, 140], 150);
    kit.lathe(Vec3::ZERO, &[(0.0, 0.004), (0.105, 0.0), (0.135, 0.26), (0.140, 0.262), (0.128, 0.262), (0.100, 0.012), (0.0, 0.012)], 18, tin);
    kit.lathe(Vec3::ZERO, &[(0.122, 0.20), (0.0, 0.20)], 18, plain([226, 222, 204], 120));
    let bow: Vec<Vec3> = (0..=10).map(|it| it as f32 / 10.0).map(|it| vec3(0.137 * (1.0 - 2.0 * it), 0.25 + 0.012 * (std::f32::consts::PI * it).sin(), 0.14 * (std::f32::consts::PI * it).sin())).collect();
    kit.tube(&bow, &[0.003], 4, plain([70, 72, 76], 180));
    mesh
}

pub fn brush() -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    kit.block(vec3(-0.011, -0.02, -0.007), vec3(0.011, 0.12, 0.007), Paint::new(look::WOOD, [150, 104, 60]).aged(0.3));
    kit.block(vec3(-0.042, -0.045, -0.010), vec3(0.042, -0.02, 0.010), plain([150, 152, 156], 200));
    kit.block(vec3(-0.040, -0.105, -0.008), vec3(0.040, -0.045, 0.008), plain([214, 204, 176], 20));
    mesh
}

/// Two iced coffees in cups of clear plastic, in a carrier of cardboard that hangs below the
/// hand that holds it.
pub fn coffees() -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = kit(&mut mesh);
    let card = Paint::new(look::PAINT, [176, 140, 96]).aged(0.2).with([8, 0, 0]);
    let low = -0.30;
    kit.block(vec3(-0.115, low, -0.055), vec3(0.115, low + 0.05, 0.055), card);
    for side in [-1.0_f32, 1.0] {
        let foot = vec3(side * 0.055, low + 0.012, 0.0);
        cup(&mut kit, foot, true);
        kit.tube(&[vec3(side * 0.115, low + 0.05, 0.0), vec3(side * 0.03, -0.03, 0.0), vec3(side * 0.012, 0.0, 0.0)], &[0.004], 4, card);
    }
    mesh
}

/// A cup of clear plastic with a round lid and a straw, full of iced coffee or empty.
fn cup(kit: &mut Kit<'_>, foot: Vec3, full: bool) {
    let clear = plain([214, 220, 222], 230);
    let coffee = plain([122, 82, 52], 200);
    let walls = [(0.0, 0.0), (0.034, 0.0), (0.045, 0.135), (0.047, 0.137)];
    kit.lathe(foot, &walls, 12, if full { coffee } else { clear });
    kit.lathe(foot + Vec3::Y * 0.137, &[(0.047, 0.0), (0.040, 0.018), (0.018, 0.030), (0.0, 0.030)], 12, clear);
    kit.tube(&[foot + vec3(0.008, 0.02, 0.0), foot + vec3(0.016, 0.215, 0.0)], &[0.003], 5, plain([40, 132, 78], 120));
}

/// What a night leaves on the floor of a hall, around the origin and so far to every side: empty
/// cups, most of them on their sides.
pub fn litter([wide, deep]: [f32; 2]) -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(211);
    let clear = plain([214, 220, 222], 230);
    for _ in 0..46 {
        let at = vec3(dice.range(-wide, wide), 0.0, dice.range(-deep, deep));
        let turn = dice.range(0.0, TAU);
        if dice.unit() < 0.3 {
            cup(&mut kit(&mut mesh), at, false);
            continue;
        }
        // It lies on its side, and has rolled as far as its rim lets it.
        let way = vec3(turn.cos(), 0.0, turn.sin());
        let line = [at + Vec3::Y * 0.036, at + Vec3::Y * 0.046 + way * 0.135];
        kit(&mut mesh).tube(&line, &[0.034, 0.045], 10, clear);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_are_as_large_as_they_say() {
        let (low, high) = poster().bounds();
        assert!((high - low).truncate().abs_diff_eq(POSTER, 0.01) && high.z < 0.01, "{low} to {high}");
        let (low, high) = loudspeaker().bounds();
        assert!(low.y.abs() < 1e-3 && (high.y - HANDLE).abs() < 0.02 && (high.x - low.x - LOUDSPEAKER.x).abs() < 0.02, "{low} to {high}");
        let (low, high) = desk(0.0).bounds();
        assert!(low.y.abs() < 1e-3 && high.y > DESK.y + 0.05 && high.y < DESK.y + 0.2, "{low} to {high}");
        let (low, _) = bucket().bounds();
        assert!(low.y.abs() < 1e-3);
        // What hangs is below the hand.
        let (low, high) = coffees().bounds();
        assert!(low.y < -0.25 && high.y < 0.01, "{low} to {high}");
    }

    #[test]
    fn the_lamps_hang_between_the_walls_and_shine_once_there_is_current() {
        let lamps = |share: f32| garland(share).corners.iter().filter(|it| it.look[0] == look::LAMP).count();
        assert!(lamps(0.0) == 0 && lamps(1.0) > 1000);
        let (low, high) = garland(1.0).bounds();
        assert!(low.x < -8.5 && high.x > 8.5 && low.y > 2.4 && high.y < 3.8 && low.z > 13.0, "{low} to {high}");
        assert_eq!(garland(0.0).triangles(), garland(1.0).triangles());
        assert!(litter([4.0, 6.0]).triangles() > 400);
    }
}
