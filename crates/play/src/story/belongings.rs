//! Small things of the first chapter that people hold, or that stand in front of them: a plate
//! of rice and its spoon, a glass of tea, a key, a shirt, and money sorted into piles. Like all
//! of `things` they are built as they are held, with x to the left of whoever looks at them, y
//! up and their front along z. What stands has its origin in the middle of its foot.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use studio_town::Mesh;
use studio_town::mesh::{Kit, Paint, look};

use super::things::{kit, plain};

const STEEL: Paint = Paint::new(look::PAINT, [182, 184, 186]).with([222, 0, 0]).aged(0.05);

/// Some number from 0 to 1 that is always the same for the same place in a row.
fn luck(number: usize) -> f32 {
    (number as f32 * 0.618_034 + 0.37 * (number as f32 * 1.7).sin()).rem_euclid(1.0)
}

/// Half as far from the middle to every side as `half` says, which looks to `out` and is uneven.
fn heap(kit: &mut Kit<'_>, foot: Vec3, half: Vec3, uneven: f32, paint: Paint) {
    let at = |u: f32, v: f32| {
        let (turn, far) = (TAU * u, 1.0 - v);
        // At its top all sides meet, so there it is even.
        let bumps = 1.0 + uneven * far * ((3.0 * turn + 7.0 * v).sin() + 0.7 * (5.0 * turn - 9.0 * v).sin());
        let rim = 1.0 + 0.5 * uneven * (2.0 * turn + 1.0).sin();
        foot + vec3(turn.cos() * far * half.x * rim, half.y * (1.0 - far.powf(2.4)) * bumps, turn.sin() * far * half.z * rim)
    };
    kit.surface([18, 6], vec2(0.1, 0.05), &at, &|it| it - foot + Vec3::Y * 0.01, 1.0, paint);
}

/// A grain of rice that lies somewhere and points somewhere.
fn grain(kit: &mut Kit<'_>, at: Vec3, along: Vec3, paint: Paint) {
    let along = along.normalize_or(Vec3::X);
    let aside = along.any_orthonormal_vector();
    let up = along.cross(aside);
    const LONG: f32 = 0.0032;
    const THICK: f32 = 0.0011;
    let ring = [aside, up, -aside, -up].map(|it| it * THICK);
    // As thick as in its middle nearly up to its ends, which are blunt.
    let full = along * 0.62 * LONG;
    for index in 0..4 {
        let (one, two) = (ring[index], ring[(index + 1) % 4]);
        kit.face([at + one - full, at + two - full, at + two + full, at + one + full], one + two, 1.0, paint);
        for end in [-1.0, 1.0] {
            kit.tri([at + one + full * end, at + two + full * end, at + along * LONG * end], one + two, 1.0, paint);
        }
    }
}

const RICE: Paint = Paint::new(look::PAINT, [240, 236, 222]).with([45, 0, 0]).aged(0.0);
const BONE: Paint = Paint::new(look::PAINT, [226, 212, 182]).with([60, 0, 0]).aged(0.0);

/// Half as wide as the plate, how high its rim is, and how high above the table one eats.
const PLATE: f32 = 0.118;
const RIM: f32 = 0.019;
const FLOOR: f32 = 0.0085;

/// White enamel with a blue rim, as Ibu Komang has them, with rice, greens, sambal and the tail
/// of a fried fish. `share` tells how much of that is left: at 0 there are some grains and bones.
pub fn plate(mesh: &mut Mesh, share: f32) {
    let share = share.clamp(0.0, 1.0);
    let mut kit = kit(mesh);
    let enamel = Paint::new(look::PAINT, [232, 232, 226]).with([190, 0, 0]).aged(0.08);
    let inner = [(PLATE, RIM), (0.90 * PLATE, 0.0155), (0.62 * PLATE, FLOOR + 0.0004), (0.54 * PLATE, FLOOR), (0.0, FLOOR)];
    kit.lathe(Vec3::ZERO, &[(0.0, 0.002), (0.56 * PLATE, 0.0), (0.60 * PLATE, 0.0005), (0.90 * PLATE, 0.0135), (PLATE, RIM - 0.0015), (PLATE, RIM)], 40, enamel);
    kit.lathe(Vec3::ZERO, &inner, 40, enamel);
    let rim = [(0.985 * PLATE, RIM - 0.0032), (1.004 * PLATE, RIM - 0.0010), (1.002 * PLATE, RIM + 0.0008), (0.975 * PLATE, RIM - 0.0004), (0.955 * PLATE, RIM - 0.0018)];
    kit.lathe(Vec3::ZERO, &rim, 40, Paint { colour: [42, 72, 140], ..enamel });

    // Where a spoon has been there is a thin film of sauce, thinner towards its edge.
    let smear = |kit: &mut Kit<'_>, at: Vec2, half: Vec2, tilt: f32, colour: [u8; 3]| {
        for ring in 0..5 {
            let far = 1.0 - 0.17 * ring as f32;
            let rim: Vec<Vec3> = (0..28)
                .map(|it| {
                    let angle = TAU * it as f32 / 28.0;
                    let uneven = 1.0 + 0.13 * (3.0 * angle + 60.0 * at.x).sin() + 0.08 * (5.0 * angle + ring as f32).sin();
                    let it = Vec2::from_angle(tilt).rotate(Vec2::from_angle(angle) * half * far * uneven);
                    vec3(at.x + it.x, FLOOR + 0.0002 + 0.00012 * ring as f32, at.y + it.y)
                })
                .collect();
            let thick = 0.22 + 0.195 * ring as f32;
            let mixed = [0, 1, 2].map(|it| (f32::from(enamel.colour[it]) * (1.0 - thick) + f32::from(colour[it]) * thick) as u8);
            kit.fan(&rim, Vec3::Y, 1.0, plain(mixed, 180));
        }
    };
    if share < 0.98 {
        for (x, z, long, wide, tilt) in [(0.022, -0.020, 0.030, 0.015, 0.3), (0.004, 0.004, 0.022, 0.009, -0.5), (-0.040, -0.016, 0.017, 0.012, 0.9)] {
            smear(&mut kit, vec2(x, z), vec2(long, wide), tilt, [222, 196, 150]);
        }
        smear(&mut kit, vec2(-0.022, 0.014), vec2(0.021, 0.009), -0.6, [206, 138, 92]);
    }

    // The rice: a heap that gets smaller from the side of whoever eats it, and its grains.
    let size = share.powf(0.42);
    let middle = vec3(0.022, FLOOR - 0.001, -0.014 + 0.018 * (1.0 - size));
    let half = vec3(0.056, 0.036, 0.047) * vec3(size, size.powf(1.3), size);
    if share > 0.03 {
        heap(&mut kit, middle, half, 0.055, RICE);
        let count = 230.0 * size * size;
        for index in 0..count as usize {
            let turn = Vec2::from_angle(2.399_963 * index as f32);
            let far = ((index as f32 + 0.5) / count).sqrt() * 0.98;
            let up = half.y * (1.0 - far.powf(2.4));
            let at = middle + vec3(turn.x * far * half.x, up + 0.0002, turn.y * far * half.z);
            // It lies on the heap, whichever way it points.
            let way = Vec2::from_angle(TAU * luck(index));
            let falls = -2.4 * far.powf(1.4) * half.y / half.x * way.dot(turn);
            grain(&mut kit, at, vec3(way.x, falls + 0.24 * (luck(index + 40) - 0.5), way.y), RICE);
        }
    }
    // Some have gone astray, and in the end nothing else is left.
    for index in 0..(26.0 - 10.0 * share) as usize {
        let turn = Vec2::from_angle(2.399_963 * index as f32 + 0.9);
        let far = 0.018 + 0.048 * luck(index + 11);
        let way = Vec2::from_angle(TAU * luck(2 * index + 5));
        grain(&mut kit, vec3(turn.x * far + 0.006, FLOOR + 0.0011, turn.y * far - 0.004), vec3(way.x, 0.0, way.y), RICE);
    }

    greens(&mut kit, vec3(-0.044, FLOOR, -0.020), share);
    fish(&mut kit, vec3(0.006, FLOOR, 0.046), share);
    let hot = share.powf(0.6);
    smear(&mut kit, vec2(-0.030, 0.020), vec2(0.012, 0.010) * (0.6 + 0.4 * hot), 0.4, [178, 62, 36]);
    if hot > 0.25 {
        heap(&mut kit, vec3(-0.030, FLOOR, 0.020), vec3(0.012, 0.0085, 0.010) * hot, 0.12, plain([164, 30, 16], 205));
    }
}

/// Water spinach out of the pan: dark leaves and lighter stalks, all over each other.
fn greens(kit: &mut Kit<'_>, middle: Vec3, share: f32) {
    let leaf = plain([44, 80, 30], 165);
    let stalk = plain([112, 144, 66], 150);
    let count = (22.0 * share.powf(0.8)).ceil() as usize + 1;
    for index in 0..count {
        let level = index as f32 / 22.0;
        let turn = Vec2::from_angle(2.399_963 * index as f32);
        let from = middle + vec3(turn.x, 0.0, turn.y) * 0.021 * (1.0 - 0.6 * level) + Vec3::Y * (0.002 + 0.020 * level);
        let way = Vec2::from_angle(TAU * luck(index + 21));
        let long = 0.024 + 0.014 * luck(index + 8);
        let line: Vec<Vec3> = (0..=5)
            .map(|it| {
                let t = it as f32 / 5.0 - 0.5;
                let bow = 0.30 * (t * 4.0 + index as f32).sin();
                let it = way * t * long + way.perp() * bow * long * 0.5;
                vec3(from.x + it.x, (from.y - 0.055 * t * t * (0.4 + level)).max(FLOOR + 0.001), from.z + it.y)
            })
            .collect();
        if index % 3 == 1 {
            kit.tube(&line, &[0.0016, 0.0019, 0.0019, 0.0018, 0.0016, 0.0010], 5, stalk);
            continue;
        }
        let at = |u: f32, v: f32| {
            let spot = v * 5.0;
            let (low, share) = ((spot as usize).min(4), spot - (spot as usize).min(4) as f32);
            let half = 0.0066 * (PI * (0.08 + 0.86 * v)).sin();
            let curl = 0.0026 * (2.0 * u - 1.0).powi(2) - 0.0014 * (9.0 * v + index as f32).sin() * (2.0 * u - 1.0);
            line[low].lerp(line[low + 1], share) + vec3(way.perp().x, 0.0, way.perp().y) * half * (2.0 * u - 1.0) + Vec3::Y * curl
        };
        kit.surface([4, 6], vec2(0.012, long), &at, &|_| Vec3::Y, 1.0, if index % 4 == 0 { leaf.shaded(1.25) } else { leaf });
    }
}

/// The tail half of a fish out of hot oil, which is eaten from where it was cut. What stays is its
/// spine with the ribs, and its fin.
fn fish(kit: &mut Kit<'_>, middle: Vec3, share: f32) {
    const LONG: f32 = 0.086;
    let skin = plain([134, 84, 38], 165);
    let dark = plain([74, 42, 20], 120);
    let flesh = plain([228, 206, 172], 70);
    // Along the plate, from the cut at 0 to where its fin begins at 1.
    let spine = |t: f32| middle + vec3(0.050 - LONG * t, 0.0085 - 0.004 * t, 0.007 * (t * 2.6).sin() - 0.004);
    let half = |t: f32| vec2(0.0225 * (1.0 - t).powf(0.75) + 0.0050, 0.0088 * (1.0 - t).powf(0.8) + 0.0022);
    let begins = 0.93 * (1.0 - share);
    kit.tube(&(0..=8).map(|it| spine(it as f32 / 8.0)).collect::<Vec<_>>(), &[0.0015, 0.0014, 0.0014, 0.0013, 0.0012, 0.0011, 0.0010, 0.0010, 0.0009], 6, BONE);
    for index in 0..11 {
        let t = 0.03 + 0.078 * index as f32;
        if t > begins + 0.02 {
            break;
        }
        for side in [-1.0_f32, 1.0] {
            let wide = half(t).x * (0.82 + 0.16 * luck(index));
            let end = spine((t + 0.10).min(1.0)) + vec3(0.0, -0.0032, side * wide);
            kit.tube(&[spine(t), spine(t + 0.05).lerp(end, 0.55) + Vec3::Y * 0.0014, end], &[0.0007, 0.0006, 0.0003], 4, BONE);
        }
    }
    if share > 0.02 {
        let round = |u: f32, t: f32, grown: f32| {
            let turn = Vec2::from_angle(TAU * u) * (half(t) + Vec2::splat(grown));
            // It lies on its side, and is flat where it lies.
            spine(t) + vec3(0.0, (turn.y).max(-0.0075 + 0.004 * t), turn.x)
        };
        let out = |it: Vec3| it - spine(((middle.x + 0.050 - it.x) / LONG).clamp(0.0, 1.0));
        kit.surface([20, 10], vec2(0.09, LONG), &|u, v| round(u, begins + (1.0 - begins) * v, 0.0), &out, 1.0, skin);
        // Cuts across it, which are nearly black from the oil.
        for index in 0..4 {
            let t = 0.16 + 0.19 * index as f32;
            if t > begins + 0.04 {
                let at = |u: f32, v: f32| round(0.06 + 0.38 * u, t + 0.10 * u + 0.030 * v, 0.0004);
                kit.surface([8, 1], vec2(0.03, 0.002), &at, &out, 1.0, dark);
            }
        }
        let bite: Vec<Vec3> = (0..14).map(|it| round(it as f32 / 14.0, begins, -0.0003) + Vec3::X * (0.0006 + 0.0022 * luck(it))).collect();
        kit.fan(&bite, Vec3::X, 0.9, flesh);
    }
    // Its fin, in two lobes.
    let root = spine(1.0);
    for side in [-1.0_f32, 1.0] {
        let tip = root + vec3(-0.022, 0.0005, side * 0.015);
        kit.tri([root + vec3(0.003, 0.0004, side * -0.001), root + vec3(-0.011, 0.0016, side * 0.001), tip], Vec3::Y, 1.0, dark);
        kit.tri([root + vec3(0.003, 0.0004, side * -0.001), root + vec3(-0.004, 0.0008, side * 0.0065), tip], Vec3::Y, 1.0, dark.shaded(1.3));
    }
}

/// How far below the end of its handle the bowl of a spoon has its middle, seen from where its
/// origin is, in the middle of all of it.
const BOWL: f32 = -0.065;

/// Along its y goes the handle, and at the lower end is the bowl, whose hollow looks along z.
/// There can be rice in it.
pub fn spoon(mesh: &mut Mesh, full: bool) {
    let mut kit = kit(mesh);
    let bowl = |u: f32, far: f32, deep: f32| {
        let turn = Vec2::from_angle(TAU * u);
        // A little more pointed at its tip.
        let wide = 0.0205 * (1.0 + 0.10 * turn.y);
        vec3(turn.x * wide * far, BOWL + 0.030 * turn.y * far, -deep * (1.0 - far * far))
    };
    kit.surface([24, 6], vec2(0.06, 0.03), &|u, v| bowl(u, v, 0.0088), &|_| Vec3::Z, 0.95, STEEL);
    kit.surface([24, 6], vec2(0.06, 0.03), &|u, v| bowl(u, v, 0.0098) - Vec3::Z * 0.0004, &|_| Vec3::NEG_Z, 0.95, STEEL);
    // The handle rises out of the bowl, and comes down again to its end.
    let bow = |y: f32| {
        let t = ((y + 0.040) / 0.135).clamp(0.0, 1.0);
        0.0075 * (PI * (0.82 * t).powf(0.75)).sin() - 0.0065 * t * t
    };
    let round = |u: f32, v: f32| {
        // The last third of the rows goes round its end.
        let around = ((v - 0.66).max(0.0) / 0.34).min(1.0) * FRAC_PI_2;
        let t = (v / 0.66).min(1.0) * 0.95 + 0.05 * around.sin();
        let y = -0.040 + 0.135 * t;
        let wide = 0.0034 + 0.0036 * (t * t * (3.0 - 2.0 * t)) + 0.0016 * (1.0 - t).powi(8);
        let turn = Vec2::from_angle(TAU * u);
        vec3(turn.x * wide * around.cos(), y, bow(y) + 0.0011 * turn.y * around.cos().sqrt())
    };
    kit.surface([10, 18], vec2(0.02, 0.135), &round, &|it| vec3(it.x * 0.2, 0.0, it.z - bow(it.y)), 0.95, STEEL);
    if full {
        let mut heaped = |half: Vec3, paint: Paint| {
            let at = |u: f32, v: f32| {
                let turn = Vec2::from_angle(TAU * u);
                let far = 1.0 - v;
                let bumps = 1.0 + 0.10 * far * ((3.0 * TAU * u + 5.0 * v).sin() + (5.0 * TAU * u).sin() * 0.6);
                vec3(turn.x * half.x * far, BOWL + turn.y * half.y * far, -0.0015 + half.z * (1.0 - far.powf(2.2)) * bumps)
            };
            kit.surface([16, 5], vec2(0.04, 0.03), &at, &|_| Vec3::Z, 1.0, paint);
        };
        heaped(vec3(0.0172, 0.0245, 0.0125), RICE);
        for index in 0..34 {
            let turn = Vec2::from_angle(2.399_963 * index as f32);
            let far = ((index as f32 + 0.5) / 34.0).sqrt();
            let at = vec3(turn.x * far * 0.0172, BOWL + turn.y * far * 0.0245, -0.001 + 0.0125 * (1.0 - far.powf(2.2)));
            let way = Vec2::from_angle(TAU * luck(index + 3));
            grain(&mut kit, at, vec3(way.x, way.y, 0.5 * (luck(index) - 0.5)), RICE);
        }
    }
}

/// How high a glass is, and how high the tea stands in a full one.
const GLASS: f32 = 0.106;
const TEA: f32 = 0.082;

/// A plain glass with thick walls, as every warung has them, with hot tea in it. `share` tells how
/// much of the tea is left.
pub fn glass(mesh: &mut Mesh, milk: bool, share: f32) {
    let mut kit = kit(mesh);
    let clear = Paint::new(look::PAINT, [188, 202, 198]).with([248, 0, 0]).aged(0.0);
    let tea = Paint { colour: if milk { [190, 138, 90] } else { [142, 64, 18] }, ..clear };
    let radius = |y: f32| 0.0295 + 0.0065 * (y / GLASS).powf(0.8);
    let level = 0.010 + (TEA - 0.010) * share.clamp(0.0, 1.0);
    // A foot of glass alone, then what is behind the wall: tea, and above it nothing.
    kit.lathe(Vec3::ZERO, &[(0.0, 0.0018), (0.024, 0.0010), (0.0275, 0.0), (radius(0.0), 0.0030), (radius(0.010), 0.010)], 28, clear);
    if share > 0.01 {
        kit.lathe(Vec3::ZERO, &[(radius(0.010), 0.010), (radius(0.5 * level), 0.5 * level), (radius(level), level)], 28, tea);
        kit.lathe(Vec3::Y * level, &[(radius(level) - 0.0022, 0.0009), (radius(level) - 0.0040, 0.0), (0.0, 0.0)], 28, if milk { tea.shaded(1.12) } else { tea.shaded(0.8) });
    }
    kit.lathe(Vec3::ZERO, &[(radius(level), level), (radius(GLASS), GLASS - 0.0012), (radius(GLASS) - 0.0011, GLASS), (radius(GLASS) - 0.0022, GLASS - 0.0012)], 28, clear);
    let inner: Vec<(f32, f32)> = [1.0, 0.66, 0.33, 0.0].map(|t| level + (GLASS - 0.0012 - level) * t).map(|y| (radius(y) - 0.0022, y)).into();
    kit.lathe(Vec3::ZERO, &inner, 28, clear.shaded(0.82));
}

/// The key of a scooter and a wooden tag, both on a ring. Its origin is in the middle of the ring,
/// from which the others hang down.
pub fn key(mesh: &mut Mesh) {
    const RING: f32 = 0.0125;
    let mut kit = kit(mesh);
    let ring: Vec<Vec3> = (0..=20).map(|it| (Vec2::from_angle(TAU * it as f32 / 20.0) * RING).extend(0.0)).collect();
    kit.tube(&ring, &[0.0010], 6, STEEL);
    // Each hangs from the lowest place of the ring, a little to its own side.
    let from = |tilt: f32, front: f32| move |at: Vec3| Quat::from_rotation_z(tilt) * at + vec3(0.0, -RING, front);
    let hangs = from(-0.16, 0.0);
    let steel = STEEL.shaded(0.92);
    let black = plain([26, 27, 30], 90);
    let mut slab = |hangs: &dyn Fn(Vec3) -> Vec3, outline: &[Vec2], [behind, front]: [f32; 2], paint: Paint| {
        let place = |it: Vec2, z: f32| hangs(it.extend(z));
        for (z, way) in [(behind, Vec3::NEG_Z), (front, Vec3::Z)] {
            let all: Vec<Vec3> = outline.iter().map(|it| place(*it, z)).collect();
            kit.fan(&all, way, 0.95, paint);
        }
        let middle = outline.iter().copied().sum::<Vec2>() / outline.len() as f32;
        for (index, &one) in outline.iter().enumerate() {
            let two = outline[(index + 1) % outline.len()];
            let out = hangs((0.5 * (one + two) - middle).extend(0.0)) - hangs(Vec3::ZERO);
            kit.face([place(one, behind), place(two, behind), place(two, front), place(one, front)], out, 0.9, paint);
        }
    };
    let head: Vec<Vec2> = [
        (-0.0050, 0.0040), (0.0050, 0.0040), (0.0110, -0.0010), (0.0125, -0.0110), (0.0105, -0.0210), (0.0060, -0.0270), (-0.0060, -0.0270),
        (-0.0105, -0.0210), (-0.0125, -0.0110), (-0.0110, -0.0010),
    ]
    .map(Vec2::from)
    .into();
    slab(&hangs, &head, [-0.0036, 0.0036], black);
    let blade: Vec<Vec2> = [
        (-0.0036, -0.0265), (0.0036, -0.0265), (0.0036, -0.0360), (0.0026, -0.0375), (0.0036, -0.0395), (0.0024, -0.0430), (0.0036, -0.0465),
        (0.0028, -0.0500), (0.0036, -0.0530), (0.0012, -0.0600), (-0.0018, -0.0600), (-0.0036, -0.0570),
    ]
    .map(Vec2::from)
    .into();
    slab(&hangs, &blade, [-0.0011, 0.0011], steel);
    for z in [-0.0012, 0.0012] {
        let line = [vec2(-0.0012, -0.0275), vec2(0.0004, -0.0275), vec2(0.0004, -0.0560), vec2(-0.0012, -0.0560)];
        kit.face(line.map(|it| hangs(it.extend(z))), Vec3::Z * z, 0.9, steel.shaded(0.55));
    }
    // The tag: a piece of a branch, sawn by hand, on a bit of string.
    let hangs = from(0.42, 0.0085);
    let string = plain([196, 178, 140], 8);
    let loops = [vec3(0.0, 0.002, 0.0), vec3(0.0016, -0.006, 0.0), vec3(0.0, -0.0150, 0.0042), vec3(-0.0016, -0.006, 0.0), vec3(0.0, 0.002, 0.0)];
    kit.tube(&loops.map(&hangs), &[0.0007], 5, string);
    let wood = Paint::new(look::WOOD, [176, 128, 78]).aged(0.12);
    let outline: Vec<Vec2> = (0..26)
        .map(|it| TAU * it as f32 / 26.0)
        .map(|it| Vec2::from_angle(it) * vec2(0.0135, 0.0270) * (1.0 + 0.025 * (3.0 * it + 1.0).sin()) + vec2(0.0, -0.0365))
        .collect();
    let middle = vec2(0.0, -0.0365);
    let place = |it: Vec2, z: f32| hangs(it.extend(z));
    for (z, way) in [(-0.0035, Vec3::NEG_Z), (0.0035, Vec3::Z)] {
        // Its edges are rounded off by all the pockets it has been in.
        let inner: Vec<Vec2> = outline.iter().map(|it| middle + (*it - middle) * 0.88).collect();
        kit.fan(&inner.iter().map(|it| place(*it, z)).collect::<Vec<_>>(), way, 0.95, wood);
        for index in 0..outline.len() {
            let next = (index + 1) % outline.len();
            let places = [place(inner[index], z), place(inner[next], z), place(outline[next], 0.45 * z), place(outline[index], 0.45 * z)];
            kit.face(places, way + 0.5 * (hangs((outline[index] - middle).extend(0.0)) - hangs(Vec3::ZERO)).normalize_or(way), 0.95, wood);
        }
    }
    for index in 0..outline.len() {
        let next = (index + 1) % outline.len();
        let out = hangs((outline[index] - middle).extend(0.0)) - hangs(Vec3::ZERO);
        let places = [place(outline[index], -0.0016), place(outline[next], -0.0016), place(outline[next], 0.0016), place(outline[index], 0.0016)];
        kit.face(places, out, 0.9, wood.shaded(0.8));
    }
    let hole: Vec<Vec3> = (0..8).map(|it| place(Vec2::from_angle(TAU * it as f32 / 8.0) * 0.0021 + vec2(0.0, -0.0155), 0.0037)).collect();
    kit.fan(&hole, Vec3::Z, 0.5, plain([58, 40, 26], 5));
}

/// How far it is from the middle to the edge of a square with round corners, seen along a way to
/// the edge of one without.
fn rounded(way: Vec2) -> f32 {
    (way.x.abs().powi(9) + way.y.abs().powi(9)).max(1e-9).powf(-1.0 / 9.0)
}

/// Half as wide, as high and half as deep as the folded shirt is, without its collar.
const SHIRT: Vec3 = vec3(0.122, 0.040, 0.155);

/// The shirt that the son of Pak Gede has grown out of: light blue cotton, ironed and folded. It
/// lies on its back, with its collar away from whoever looks at it from z.
pub fn shirt(mesh: &mut Mesh) {
    let mut kit = kit(mesh);
    let cotton = Paint::new(look::CLOTH, [150, 186, 216]).aged(0.0);
    let seam = cotton.shaded(0.80);
    // Folds that lie on one another, each round at its edges and a little out of line.
    const FOLDS: usize = 4;
    // The lowest one is as soft as the others, and still does not go into the table.
    const LOW: f32 = 0.0019;
    let each = SHIRT.y / FOLDS as f32;
    for fold in 0..FOLDS {
        let aside = vec2(0.0035 * (fold as f32 * 2.3).sin(), 0.0045 * (fold as f32 * 1.7 + 0.6).sin());
        let half = vec2(SHIRT.x, SHIRT.z) - Vec2::splat(0.0025 * ((fold * 3) % 4) as f32);
        let middle = vec3(aside.x, LOW + each * (fold as f32 + 0.5), aside.y);
        let at = |u: f32, v: f32| {
            // Around it goes u, and v from its lower to its upper side.
            let turn = Vec2::from_angle(TAU * u);
            let corner = rounded(turn);
            let edge = PI * (v - 0.5);
            let far = 1.0 - (each / half.x) * 0.9 * (1.0 - edge.cos());
            let soft = 1.0 + 0.10 * (7.0 * turn.x + fold as f32).sin() * turn.y;
            middle + vec3(turn.x * corner * half.x * far, 0.62 * each * edge.sin() * soft, turn.y * corner * half.y * far)
        };
        kit.surface([64, 6], vec2(0.9, 0.03), &at, &|it| it - middle, 0.55 + 0.1 * fold as f32, cotton);
    }
    let top = LOW + SHIRT.y + 0.0018;
    let sheet = |u: f32, v: f32| {
        let square = vec2(2.0 * u - 1.0, 2.0 * v - 1.0);
        let it = square * rounded(square / square.abs().max_element().max(1e-4));
        let (x, z) = (it.x * (SHIRT.x - 0.006), it.y * (SHIRT.z - 0.006));
        let falls = ((x / SHIRT.x).powi(6) + (z / SHIRT.z).powi(6)).min(1.0);
        vec3(x, top + 0.0012 * (31.0 * x + 9.0 * z).sin() * (13.0 * z).cos() - 0.004 * falls, z)
    };
    let on = |x: f32, z: f32, lift: f32| sheet(0.5 + 0.5 * x / (SHIRT.x - 0.006), 0.5 + 0.5 * z / (SHIRT.z - 0.006)) + Vec3::Y * lift;
    kit.surface([16, 18], vec2(0.24, 0.31), &sheet, &|_| Vec3::Y, 1.0, cotton);
    // Where it is buttoned, with the seams on both sides of that.
    let strip = |kit: &mut Kit<'_>, x: [f32; 2], z: [f32; 2], lift: f32, paint: Paint| {
        let at = |u: f32, v: f32| on(x[0] + (x[1] - x[0]) * u, z[0] + (z[1] - z[0]) * v, lift);
        kit.surface([1, 14], vec2(x[1] - x[0], z[1] - z[0]), &at, &|_| Vec3::Y, 1.0, paint);
    };
    strip(&mut kit, [-0.016, 0.016], [-0.100, SHIRT.z - 0.008], 0.0012, cotton.shaded(1.04));
    for x in [-0.0163, -0.0125, 0.0117, 0.0155] {
        strip(&mut kit, [x, x + 0.0008], [-0.100, SHIRT.z - 0.008], 0.0015, seam);
    }
    for index in 0..3 {
        let at = on(0.0, -0.004 + 0.056 * index as f32, 0.0012);
        kit.lathe(at, &[(0.0056, 0.0), (0.0056, 0.0014), (0.0044, 0.0021), (0.0, 0.0016)], 14, plain([236, 238, 236], 170));
        for hole in [-0.0012, 0.0012] {
            kit.level([at.x + hole - 0.0005, at.z - 0.0005, at.x + hole + 0.0005, at.z + 0.0005], at.y + 0.0022, 0.6, plain([90, 110, 130], 10));
        }
    }
    // The pocket at the chest, on the left side of whoever wears it.
    let pocket = [(-0.040, -0.050), (-0.092, -0.050), (-0.092, 0.006), (-0.066, 0.016), (-0.040, 0.006)];
    for (index, &(x, z)) in pocket.iter().enumerate() {
        let (to_x, to_z) = pocket[(index + 1) % pocket.len()];
        kit.tube(&[on(x, z, 0.0006), on(0.5 * (x + to_x), 0.5 * (z + to_z), 0.0006), on(to_x, to_z, 0.0006)], &[0.0008], 4, seam);
    }
    collar(&mut kit, on, cotton);
}

/// The collar stands up around the neck, and its two points lie on the chest.
fn collar(kit: &mut Kit<'_>, on: impl Fn(f32, f32, f32) -> Vec3, cotton: Paint) {
    const NECK: Vec3 = vec3(0.0, 0.0, -0.098);
    // Around the neck from one point to the other: 0 in front on the one side, 1 on the other.
    let ring = |t: f32, wide: f32, lift: f32| {
        let turn = Vec2::from_angle(FRAC_PI_2 + 0.30 + (TAU - 0.60) * t);
        let foot = on(NECK.x + turn.x * 0.058 * wide, NECK.z + turn.y * 0.040 * wide, 0.0);
        foot + Vec3::Y * lift
    };
    let back = |t: f32| (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt();
    kit.surface([26, 2], vec2(0.36, 0.03), &|u, v| ring(u, 0.94 + 0.04 * v, 0.001 + (0.010 + 0.016 * back(u)) * v), &|it| NECK - it.with_y(0.0) + Vec3::Y * 0.02, 0.75, cotton.shaded(0.86));
    let turned = |u: f32, v: f32| {
        // It comes over the edge and down again, and gets longer towards its points.
        let points = (2.0 * u - 1.0).abs().powf(5.0);
        let far = 0.98 + (0.16 + 0.42 * points) * v;
        ring(u, far, (0.011 + 0.016 * back(u)) * (1.0 - v).powf(0.7) + 0.0030)
    };
    kit.surface([34, 5], vec2(0.40, 0.045), &turned, &|it| it.with_y(0.0) - NECK + Vec3::Y * 0.05, 1.0, cotton.shaded(1.03));
    let seam = cotton.shaded(0.80);
    let line: Vec<Vec3> = (0..=34).map(|it| turned(it as f32 / 34.0, 0.90) + Vec3::Y * 0.0006).collect();
    kit.tube(&line, &[0.0006], 4, seam);
    kit.lathe(on(0.0, NECK.z + 0.046, 0.004), &[(0.0056, 0.0), (0.0056, 0.0014), (0.0044, 0.0021), (0.0, 0.0016)], 14, plain([236, 238, 236], 170));
}

/// How high every note of Nirwana is, and how long each kind: one, two, five, ten, twenty, fifty
/// and a hundred thousand rusos. The more, the longer. scripts/make-notes.py draws them so.
const NOTE: f32 = 0.066;
const LONG: [f32; 7] = [0.120, 0.126, 0.132, 0.138, 0.144, 0.150, 0.156];
const ONE: usize = 0;
const TWO: usize = 1;
const FIVE: usize = 2;
const TEN: usize = 3;
const TWENTY: usize = 4;
const FIFTY: usize = 5;
const HUNDRED: usize = 6;
/// Pixels along a page of notes, and around each note on it.
const PAGE: f32 = 1024.0;
const SPARE: f32 = 6.0;
/// What lies there when he pays for his room, and how many of each: a hundred thousand.
const PILES: [(usize, usize); 3] = [(FIVE, 4), (TEN, 4), (TWENTY, 2)];
/// What he pays with at the harbour, from the first note on: a hundred and ten thousand.
const BILLS: [usize; 5] = [FIFTY, TWENTY, TWENTY, TEN, TEN];
/// What he has in his other hand meanwhile, from his palm outwards.
const SMALL: [usize; 8] = [ONE, TWO, TWO, FIVE, FIVE, TEN, TWENTY, FIFTY];
/// What Bobby's people count: the palm first.
const LARGE: [usize; 5] = [HUNDRED, FIFTY, HUNDRED, HUNDRED, FIFTY];
/// From the middle of one pile to that of the next one.
const APART: f32 = 0.165;

/// Where one side of a note is printed on its page: the left, upper, right and lower edge.
fn printed(kind: usize, back: bool) -> [f32; 4] {
    let fine = ((PAGE - 2.0 * SPARE) / LONG[kind]).min((0.5 * PAGE - 2.0 * SPARE) / NOTE);
    let (wide, high) = ((LONG[kind] * fine).round(), (NOTE * fine).round());
    let top = ((0.5 * PAGE - high) / 2.0).floor() + if back { 0.5 * PAGE } else { 0.0 };
    let left = ((PAGE - wide) / 2.0).floor();
    [left, top, left + wide, top + high].map(|it| it / PAGE)
}

/// One side of a note with all that is printed on it: `at` gives its places from the upper
/// edge of the print to the lower one and from its left end to its right one, and `out` is
/// where it looks. `around` turns the print by half a circle.
fn side(kit: &mut Kit<'_>, kind: usize, back: bool, around: bool, out: Vec3, at: &dyn Fn(f32, f32) -> Vec3) {
    let [mut left, mut top, mut right, mut bottom] = printed(kind, back);
    // Seen from below, as when it is turned around, its left end is on the other side.
    if around != (out.y < 0.0) {
        std::mem::swap(&mut left, &mut right);
    }
    if around {
        std::mem::swap(&mut top, &mut bottom);
    }
    let page = (studio_assets::town::FIRST_NOTE + kind) as u8;
    let first = kit.mesh.corners.len();
    kit.surface([4, 6], Vec2::ONE, at, &|_| out, 0.95, Paint::new(look::SIGN, [255; 3]).aged(0.0).with([page, 1, 0]));
    for corner in &mut kit.mesh.corners[first..] {
        let [down, along] = corner.uv;
        corner.uv = [left + (right - left) * along, top + (bottom - top) * down];
    }
}

/// Notes on each other, the first one lowest, lying across in front of whoever looks along z.
/// Each is a little aside and turned, as far as `untidy` says.
fn pile(kit: &mut Kit<'_>, kinds: &[usize], middle: Vec2, untidy: f32) {
    let edge = plain([214, 208, 190], 12);
    for (index, &kind) in kinds.iter().enumerate() {
        let half = vec2(0.5 * NOTE, 0.5 * LONG[kind]);
        let turn = Vec2::from_angle(untidy * 0.10 * (luck(7 * kind + index + 1) - 0.5));
        let off = (vec2(luck(5 * kind + index), luck(3 * kind + 2 * index + 9)) * 0.006 - Vec2::splat(0.003)) * untidy;
        let low = 0.0007 * index as f32;
        // Paper that has been in many hands is not flat: it has been folded in its middle, and its
        // ends and edges come up. The higher it lies the more, so that none goes through another.
        let bent = 0.55 + 0.1 * index as f32;
        let lifts = |x: f32, z: f32| bent * (0.0016 * (z / 0.07).powi(2) + 0.0008 * (x / 0.03).powi(2) + 0.0009 * (z / half.y).abs());
        let place = |x: f32, z: f32, up: f32| {
            let it = turn.rotate(vec2(z, -x)) + off + middle;
            vec3(it.x, low + up + lifts(x, z), it.y)
        };
        let sheet = |up: f32| move |u: f32, v: f32| place((2.0 * u - 1.0) * half.x, (2.0 * v - 1.0) * half.y, up);
        // They lie so that whoever is across can read them, as the camera is. Every third one
        // lies the other way round, and in a heap one lies on its face.
        let around = index % 3 != 2;
        let back = untidy > 2.0 && index % 4 == 2;
        side(kit, kind, back, around, Vec3::Y, &sheet(0.0006));
        if index == 0 {
            side(kit, kind, !back, around, Vec3::NEG_Y, &sheet(0.0));
        }
        for (x, z) in [(-1.0_f32, 0.0_f32), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            let (a, b) = if x == 0.0 { (vec2(-half.x, z * half.y), vec2(half.x, z * half.y)) } else { (vec2(x * half.x, -half.y), vec2(x * half.x, half.y)) };
            kit.face([place(a.x, a.y, 0.0), place(b.x, b.y, 0.0), place(b.x, b.y, 0.0006), place(a.x, a.y, 0.0006)], vec3(z, 0.0, -x), 0.8, edge);
        }
    }
}

/// Small piles of notes on a table, one beside the other, sorted by size, the smallest on the left
/// of whoever has laid them there and looks along z. There are as many of them as `piles` says.
pub fn notes(mesh: &mut Mesh, piles: usize) {
    let mut kit = kit(mesh);
    for (number, &(kind, count)) in PILES.iter().enumerate().take(piles) {
        pile(&mut kit, &[kind].repeat(count), vec2((number as f32 - 1.0) * APART, 0.0), 1.0);
    }
}

/// One of these piles by itself, the first, second or third, on its way to the table.
pub fn note(mesh: &mut Mesh, which: usize) {
    let (kind, count) = PILES[which.clamp(1, PILES.len()) - 1];
    pile(&mut kit(mesh), &[kind].repeat(count), Vec2::ZERO, 1.0);
}

/// All of them on each other in a hand, or without those that he has laid down already: the last
/// so many kinds, the largest below. It is as long as y and looks along z.
pub fn wad(mesh: &mut Mesh, kinds: usize) {
    let left = &PILES[PILES.len() - kinds.clamp(1, PILES.len())..];
    let all: Vec<usize> = left.iter().rev().flat_map(|&(kind, count)| [kind].repeat(count)).collect();
    stack(mesh, &all);
}

/// A few small notes in a hand, as they came out of a pocket.
pub fn small(mesh: &mut Mesh) {
    stack(mesh, &SMALL);
}

/// Large notes in a hand, as somebody counts them.
pub fn large(mesh: &mut Mesh) {
    stack(mesh, &LARGE);
}

/// Notes in a hand, the first one in the palm.
fn stack(mesh: &mut Mesh, kinds: &[usize]) {
    let mut lying = Mesh::default();
    pile(&mut kit(&mut lying), kinds, Vec2::ZERO, 1.2);
    // What is up there looks out of the hand, and what is long there is upright.
    let upright = Mat4::from_cols(Vec4::Y, Vec4::Z, Vec4::X, Vec4::W);
    mesh.put(&lying, Mat4::from_translation(Vec3::Z * -0.0045) * upright);
}

/// The bundles that lie on top in the bag of cash, whose own are only smears of colour: what
/// each is made of, how far its middle is to the left of that of the bag, how high it is there,
/// how much it rises to the left and to the front, where its front end is, and whether its notes
/// lie the other way round. Measured on the model of the bag.
const BUNDLES: [(usize, [f32; 5], bool); 5] = [
    (FIFTY, [0.132, 0.2753, 0.144, 0.197, 0.0285], false),
    (HUNDRED, [0.066, 0.2683, 0.075, 0.201, 0.0385], true),
    (HUNDRED, [0.0, 0.2608, 0.064, 0.211, 0.0465], false),
    (HUNDRED, [-0.066, 0.2485, 0.181, 0.216, 0.056], false),
    (FIFTY, [-0.132, 0.2213, 0.154, 0.254, 0.057], true),
];
/// How thick a hundred notes are, and how wide the band of paper around them is.
const BUNDLE: f32 = 0.012;
const BAND: f32 = 0.026;

/// A layer of bundles for the bag of cash, in its frame: its front looks along z.
pub fn bundles(mesh: &mut Mesh) {
    let mut kit = kit(mesh);
    let edge = plain([206, 198, 176], 12);
    let band = plain([236, 234, 226], 20);
    for (kind, [middle, high, left, front, end], around) in BUNDLES {
        let (wide, long) = (0.5 * NOTE, LONG[kind]);
        // From its right side to its left one, and from its back end to its front one.
        let place = |across: f32, along: f32, up: f32| {
            let (x, z) = (wide * (2.0 * across - 1.0), end - long * (1.0 - along));
            vec3(middle + x, high + left * x + front * z + up, z)
        };
        side(&mut kit, kind, false, around, Vec3::Y, &|u, v| place(u, v, 0.0));
        let walls = [(0.0, 0.0, 1.0, 0.0), (1.0, 0.0, 1.0, 1.0), (1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0)];
        for (a, b, c, d) in walls {
            let out = vec3(a + c - 1.0, 0.0, b + d - 1.0);
            kit.face([place(a, b, -BUNDLE), place(c, d, -BUNDLE), place(c, d, 0.0), place(a, b, 0.0)], out, 0.7, edge);
        }
        // The band lies around its middle.
        let (from, to) = (0.5 - 0.5 * BAND / long, 0.5 + 0.5 * BAND / long);
        let over = 0.0005;
        kit.face([place(0.0, from, over), place(1.0, from, over), place(1.0, to, over), place(0.0, to, over)], Vec3::Y, 0.95, band);
        for across in [0.0, 1.0] {
            let out = vec3(2.0 * across - 1.0, 0.0, 0.0);
            let outside = |along: f32, up: f32| place(across, along, up) + out * over;
            kit.face([outside(from, -BUNDLE), outside(to, -BUNDLE), outside(to, over), outside(from, over)], out, 0.7, band);
        }
    }
}

/// Small notes that somebody counts onto a board, one onto the other: so many of five, each as
/// it has fallen.
pub fn bills(mesh: &mut Mesh, count: usize) {
    pile(&mut kit(mesh), &BILLS[..count.clamp(1, BILLS.len())], Vec2::ZERO, 2.6);
}

/// One of them by itself, as it is in his hand before it lies there. They are counted from 1 on.
pub fn bill(mesh: &mut Mesh, which: usize) {
    pile(&mut kit(mesh), &[BILLS[which.clamp(1, BILLS.len()) - 1]], Vec2::ZERO, 2.6);
}

/// One of several heaps of large notes, as somebody makes them who counts what was in a bag:
/// so many hundreds with a fifty among them here and there, and no heap like the one beside it.
pub fn hoard(mesh: &mut Mesh, count: usize, which: usize) {
    let kinds: Vec<usize> = (0..count.max(1)).map(|index| if (2 * index + which) % 5 == 3 { FIFTY } else { HUNDRED }).collect();
    pile(&mut kit(mesh), &kinds, Vec2::ZERO, 1.7 + 0.25 * (which % 3) as f32);
}

#[cfg(test)]
mod tests {
    use studio_assets::town::{FIRST_NOTE, NOTE_PAGES};
    use studio_town::Corner;

    use super::*;

    #[test]
    fn every_note_has_its_own_page_and_fits_on_half_of_it() {
        assert_eq!(LONG.len(), NOTE_PAGES);
        for (kind, long) in LONG.iter().enumerate() {
            for back in [false, true] {
                let [left, top, right, bottom] = printed(kind, back);
                let half = if back { 0.5 } else { 0.0 };
                assert!(left >= SPARE / PAGE && right <= 1.0 - SPARE / PAGE && top >= half + SPARE / PAGE && bottom <= half + 0.5 - SPARE / PAGE);
                // The picture is as long and as high as the note is, so that nothing is stretched.
                let shape = (right - left) / (bottom - top);
                assert!((shape / (long / NOTE) - 1.0).abs() < 0.004, "{kind}: {shape}");
            }
        }
    }

    #[test]
    fn notes_are_printed_on_both_sides_and_never_as_in_a_mirror() {
        let mut mesh = Mesh::default();
        bills(&mut mesh, 5);
        notes(&mut mesh, 3);
        small(&mut mesh);
        bundles(&mut mesh);
        let corner = |index: u32| mesh.corners[index as usize];
        let printed: Vec<&[u32]> = mesh.indices.chunks(3).filter(|it| corner(it[0]).look[0] == look::SIGN).collect();
        // Five and ten and eight and five upper sides, and four piles and a hand show what is below.
        assert_eq!(printed.len(), (5 + 10 + 8 + 5 + 5) * 48);
        let mut backs = 0;
        for three in printed {
            let [a, b, c] = [0, 1, 2].map(|it| corner(three[it]));
            assert!((FIRST_NOTE..FIRST_NOTE + NOTE_PAGES).contains(&usize::from(a.look[1])) && a.look[2] == 1);
            backs += usize::from(a.uv[1] > 0.5);
            // Seen from where it faces, its corners go around the other way than on its page,
            // whose rows are counted downwards: then nothing is printed as in a mirror.
            let place = |it: Corner| Vec3::from(it.position);
            let faces = (place(b) - place(a)).cross(place(c) - place(a));
            let out = vec3(a.normal[0].into(), a.normal[1].into(), a.normal[2].into());
            let on_page = (Vec2::from(b.uv) - Vec2::from(a.uv)).perp_dot(Vec2::from(c.uv) - Vec2::from(a.uv));
            assert!(faces.dot(out) > 0.0 && on_page < 0.0, "{faces} {out} {on_page}");
        }
        assert_eq!(backs, 6 * 48);
    }
}
