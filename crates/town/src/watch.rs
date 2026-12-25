//! Bobby's watch: gold, heavier than it looks, and with words on its back. Its bracelet is open,
//! so that it lies across two hands. x runs to the right of whoever reads the time, y to the
//! twelve, z out of the glass, and its back lies on the origin.
//!
//! It lies on its back while it is built, with its glass up and its twelve away from whoever
//! builds it, which is where z comes from. There x runs to their left.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Vec2, Vec3, Vec3Swizzles, vec2, vec3};

use crate::lettering::Hand;
use crate::mesh::{Detail, Kit, Mesh, Paint, look};

/// What is engraved on its back, a line at a time.
const WORDS: [&str; 2] = ["ALWAYS", "ON TIME"];

const GOLD: Paint = metal([206, 152, 62], 214);
const BRIGHT: Paint = metal([224, 176, 88], 238);
/// Its back is brushed, or a lamp would show in it as a point and leave the words in the dark.
const BRUSHED: Paint = metal([224, 176, 88], 196);
/// Where the links rub against each other, and what has been cut into the metal.
const DEEP: Paint = metal([92, 60, 22], 90);
const DIAL: Paint = metal([232, 216, 176], 190);
const INK: Paint = metal([44, 32, 20], 120);

const fn metal(colour: [u8; 3], gloss: u8) -> Paint {
    Paint::new(look::PAINT, colour).with([gloss, 0, 0]).aged(0.0)
}

/// How far the case reaches from its middle, where its glass is and how high its rim is.
const CASE: f32 = 0.0192;
const GLASS: f32 = 0.0086;
const RIM: f32 = 0.0096;
/// How long a link is with the gap behind it, how many there are on each side, and by how much
/// each is turned against the one before it: a bracelet that is worn stays a little bent.
const LINK: f32 = 0.0058;
const LINKS: usize = 11;
const BEND: f32 = 0.018;
/// It is in the middle of the case, as seen from the side.
const MIDDLE: f32 = 0.0042;
/// Two kilometres from the middle of the world a place is only known to a quarter of a millimetre,
/// so whatever lies on something else lies this much higher, or it would shimmer through it.
const OVER: f32 = 0.0004;

/// The whole watch. `flat` straightens its bracelet, for a table.
pub fn watch(flat: bool) -> Mesh {
    let mut lying = Mesh::default();
    let mut kit = Kit::new(&mut lying, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0));
    case(&mut kit);
    dial(&mut kit);
    engraved(&mut kit);
    for side in [-1.0, 1.0] {
        bracelet(&mut lying, side, if flat { 0.0 } else { BEND });
    }
    let mut mesh = Mesh::default();
    mesh.put(&lying, Mat4::from_rotation_x(FRAC_PI_2));
    mesh
}

fn round(radius: f32, up: f32, corners: usize) -> Vec<Vec3> {
    (0..corners).map(|it| (Vec2::from_angle(TAU * it as f32 / corners as f32) * radius).extend(up).xzy()).collect()
}

fn case(kit: &mut Kit<'_>) {
    let body = [
        (0.0152, 0.0006), (0.0166, 0.0008), (0.0184, 0.0024), (CASE, 0.0040), (CASE, 0.0062), (0.0186, 0.0072),
    ];
    kit.lathe(Vec3::ZERO, &body, 48, GOLD);
    // The ring around the glass is polished, and cut all around like the edge of a coin.
    let ring = [(0.0186, 0.0072), (0.0185, 0.0082), (0.0176, RIM), (0.0163, RIM), (0.0158, GLASS)];
    kit.lathe(Vec3::ZERO, &ring, 48, BRIGHT);
    for it in 0..60 {
        let turn = Vec2::from_angle(TAU * it as f32 / 60.0);
        let at = |radius: f32, aside: f32, up: f32| (turn * radius + turn.perp() * aside).extend(up).xzy();
        kit.face([at(0.0187, -0.0002, 0.0080), at(0.0187, 0.0002, 0.0080), at(0.0174, 0.0002, RIM + 0.0001), at(0.0174, -0.0002, RIM + 0.0001)], turn.extend(1.0).xzy(), 0.7, DEEP);
    }
    // The crown sits at the three, which is on the right of whoever reads it.
    let crown = [vec3(0.0006 - CASE, 0.0050, 0.0), vec3(-0.0026 - CASE, 0.0050, 0.0)];
    kit.tube(&crown, &[0.0021, 0.0023], 14, BRIGHT);
    let cap: Vec<Vec3> = round(0.0023, 0.0, 14).into_iter().map(|it| crown[1] + vec3(0.0, it.x, it.z)).collect();
    kit.fan(&cap, Vec3::NEG_X, 1.0, GOLD);
    // Four horns hold the bracelet.
    for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0_f32)] {
        let (low, high) = (vec3(0.0086 * x, 0.0016, 0.0140 * z), vec3(0.0114 * x, 0.0062, 0.0212 * z));
        kit.block_shaded(low.min(high), low.max(high), GOLD, [1.0, 1.0], true);
    }
}

fn dial(kit: &mut Kit<'_>) {
    kit.fan(&round(0.0159, GLASS, 48), Vec3::Y, 1.0, DIAL);
    let toward = |share: f32| {
        let (sin, cos) = (share * TAU).sin_cos();
        vec2(-sin, -cos)
    };
    let bar = |kit: &mut Kit<'_>, way: Vec2, [from, to]: [f32; 2], [wide, tip]: [f32; 2], up: f32, paint: Paint| {
        let at = |far: f32, aside: f32| (way * far + way.perp() * aside).extend(up).xzy();
        kit.face([at(from, -0.5 * wide), at(from, 0.5 * wide), at(to, 0.5 * tip), at(to, -0.5 * tip)], Vec3::Y, 1.0, paint);
    };
    for hour in 0..60 {
        let way = toward(hour as f32 / 60.0);
        let (from, wide) = if hour % 15 == 0 { (0.0108, 0.0015) } else if hour % 5 == 0 { (0.0118, 0.0010) } else { (0.0144, 0.0002) };
        bar(kit, way, [from, 0.0150], [wide, wide], GLASS + 0.0002, if hour % 5 == 0 { DEEP } else { INK });
    }
    // It has stopped, a while after nine.
    bar(kit, toward((9.0 + 23.0 / 60.0) / 12.0), [-0.0020, 0.0086], [0.0014, 0.0007], GLASS + OVER, INK);
    bar(kit, toward(23.0 / 60.0), [-0.0024, 0.0130], [0.0011, 0.0005], GLASS + 1.5 * OVER, INK);
    bar(kit, toward(51.0 / 60.0), [-0.0038, 0.0138], [0.0004, 0.0002], GLASS + 2.0 * OVER, metal([150, 34, 26], 120));
    kit.fan(&round(0.0009, GLASS + 2.3 * OVER, 12), Vec3::Y, 1.0, BRIGHT);
}

/// The back: a brushed plate with a ring around it, and the words. They run along the bracelet.
fn engraved(kit: &mut Kit<'_>) {
    // From the middle to its rim: the other way round it would face the inside of the watch.
    let plate = [(0.0, 0.0), (0.0140, 0.0), (0.0149, 0.0002), (0.0152, 0.0006)];
    kit.lathe(Vec3::ZERO, &plate, 48, BRUSHED);
    let (inner, outer) = (round(0.0131, -OVER, 48), round(0.0134, -OVER, 48));
    for it in 0..48 {
        let next = (it + 1) % 48;
        kit.face([inner[it], inner[next], outer[next], outer[it]], Vec3::NEG_Y, 0.8, DEEP);
    }
    for (words, foot) in WORDS.into_iter().zip([0.0009, -0.0052]) {
        // Whoever has turned it over around its bracelet has the twelve on their left.
        let at = |it: Vec2| vec3(foot + it.y, -OVER, it.x);
        kit.centred(Hand::Print, words, [0.0058, 0.0225], &at, Vec3::NEG_Y, INK);
    }
}

/// One half of the bracelet, from the case on: `side` is -1 towards the twelve. Each link has
/// three parts, of which the middle one is polished. The last ones are the clasp.
fn bracelet(mesh: &mut Mesh, side: f32, bend: f32) {
    let part = |mesh: &mut Mesh, now: Mat4, low: Vec3, high: Vec3, paint: Paint| {
        let mut one = Mesh::default();
        Kit::new(&mut one, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0)).block_shaded(low, high, paint, [1.0, 1.0], true);
        mesh.put(&one, now);
    };
    let mut now = Mat4::from_translation(vec3(0.0, MIDDLE, 0.0)) * Mat4::from_rotation_y(if side < 0.0 { PI } else { 0.0 });
    now *= Mat4::from_translation(vec3(0.0, 0.0, 0.0172));
    // The first one fills the room between the horns.
    part(mesh, now, vec3(-0.0084, -0.0014, -0.0020), vec3(0.0084, 0.0015, 0.0042), GOLD);
    now *= Mat4::from_translation(vec3(0.0, 0.0, 0.0047));
    for it in 0..LINKS {
        now *= Mat4::from_rotation_x(bend);
        let half = 0.0089 - 0.00016 * it as f32;
        let middle = 0.42 * half;
        let long = LINK - 0.0006;
        part(mesh, now, vec3(-0.92 * half, -0.0007, -0.0008), vec3(0.92 * half, 0.0007, LINK), DEEP);
        part(mesh, now, vec3(-middle, -0.0013, 0.0), vec3(middle, 0.0015, long), BRIGHT);
        for aside in [-1.0, 1.0] {
            let (one, two) = (aside * (middle + 0.0003), aside * half);
            part(mesh, now, vec3(one.min(two), -0.0012, 0.0), vec3(one.max(two), 0.0012, long), GOLD);
        }
        now *= Mat4::from_translation(vec3(0.0, 0.0, LINK));
    }
    // On the side of the six is the plate of the clasp, and on the other one what goes into it.
    let (half, long, thick) = if side > 0.0 { (0.0078, 0.0200, 0.0016) } else { (0.0052, 0.0085, 0.0008) };
    part(mesh, now, vec3(-half, -thick, 0.0), vec3(half, thick, long), GOLD);
    part(mesh, now, vec3(-0.5 * half, -thick - 0.0001, 0.2 * long), vec3(0.5 * half, thick + 0.0002, 0.8 * long), BRIGHT);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It lies on its back, is as long as a bracelet that one opens, and as thick as a watch.
    #[test]
    fn a_watch_is_as_large_as_a_watch() {
        let (low, high) = watch(true).bounds();
        assert!((0.17..0.23).contains(&(high.y - low.y)), "it is {} m long", high.y - low.y);
        assert!((0.036..0.045).contains(&(high.x - low.x)) && low.z.abs() < 0.001 && high.z < 0.011);
        assert!(watch(false).bounds().0.z < -0.002, "worn, its ends are bent towards its back");
    }

    /// Its crown is at the three, to the right of whoever reads the time, and its hands go round
    /// from the twelve to there: the short one points to a little after nine.
    #[test]
    fn it_goes_round_the_right_way() {
        let mesh = watch(true);
        let (low, high) = mesh.bounds();
        assert!(high.x > CASE + 0.002 && low.x > -CASE - 0.001, "the crown is on the left");
        let dark = mesh.corners.iter().filter(|it| it.tint[..3] == INK.colour && it.normal[2] > 100);
        let ends: Vec<Vec2> = dark.map(|it| vec2(it.position[0], it.position[1])).filter(|it| (0.0080..0.0088).contains(&it.length())).collect();
        assert!(!ends.is_empty() && ends.iter().all(|it| it.x < -0.007 && it.y > 0.0), "{ends:?}");
    }

    /// Its words are on the back, and nobody can read them from the front.
    #[test]
    fn the_words_are_on_its_back() {
        let mesh = watch(true);
        let ink = mesh.corners.iter().filter(|it| it.tint[..3] == INK.colour && it.normal[2] < -100);
        let (count, far) = ink.fold((0, 0.0_f32), |(count, far), it| (count + 1, far.max(vec2(it.position[0], it.position[1]).length())));
        assert!(count > 60 && far < 0.0131, "{count} corners up to {far} m from the middle");
        // The plate that they are cut into faces the same way, or no lamp would shine on it.
        let mut plate = mesh.corners.iter().filter(|it| it.look[1] == 196);
        assert!(plate.clone().count() > 150 && plate.all(|it| it.normal[2] < 0));
    }
}
