//! Ngurah Rai in miniature. Local x runs west, z south from the drop-off.
use crate::{
    dice::Dice,
    heliport,
    layout::Lot,
    mesh::{Kit, Paint, joinery, look},
    style::Style,
};
use glam::{Vec2, Vec3, vec2, vec3};
use studio_core::Lamp;

const WHITE: Paint = Paint::new(look::PAINT, [235, 232, 216]);
const GOLD: Paint = Paint::new(look::PAINT, [251, 188, 37]);
const RED: Paint = Paint::new(look::PAINT, [188, 46, 30]);
const STEEL: Paint = Paint::new(look::PAINT, [54, 62, 64]);

const TAR: Paint = Paint::new(look::CONCRETE, [77, 77, 74]).with([1, 0, 0]);
const SLAB: Paint = Paint::new(look::CONCRETE, [172, 166, 155]).with([3, 0, 0]);
const LIGHT: Paint = Paint::new(look::LAMP, [255, 226, 175]);

/// Glass that shows a room behind it (see `joinery::HALL`): panes 2.4 m wide,
/// and storeys this many metres high.
fn glass(storey: f32, kind: u8) -> Paint {
    Paint::new(look::JOINERY, [51, 79, 86]).with([120, (storey * 10.) as u8, kind])
}

// Clear only the operational areas. The shoreline and approach retain
// the island vegetation outside the infield.
pub fn distance(lot: &Lot, place: Vec2) -> f32 {
    let delta = place - lot.front;
    let scale = (lot.width / 1050.).min(lot.depth / 300.);
    let p = vec2(delta.dot(lot.right()), delta.dot(lot.into)) / scale;
    let area = |x, z, w, d| {
        let q = (p - vec2(x, z)).abs() - vec2(w, d);
        q.max(Vec2::ZERO).length() + q.max_element().min(0.) - 8.
    };
    let [x, z, w, d] = heliport::CLEAR;
    scale
        * area(0., 200., 508., 55.)
            .min(area(-35., 100., 363., 58.))
            .min(area(-48., 26., 260., 26.))
            .min(area(0., 274., 161., 26.))
            .min(area(x, z, w, d))
}

pub fn airport(kit: &mut Kit<'_>, lot: &Lot) {
    let scale = (lot.width / 1050.).min(lot.depth / 300.);
    kit.way_in(-130. * scale, 130. * scale);
    let k = &mut kit.sized(scale);
    runway(k);
    apron(k);
    terminal(k, lot);
    tower(&mut k.at(vec3(202., 0., 36.), 0.));
    heliport::heliport(k);
    // Cargo sheds and maintenance stands on the opposite side of the strip.
    k.level([-159., 254., 159., 299.], 0.03, 1., SLAB);
    for x in [-147., 147.] {
        k.level([x - 7., 223., x + 7., 268.], 0.04, 1., TAR);
        k.level([x - 0.2, 244., x + 0.2, 268.], 0.07, 1., GOLD);
    }
    for x in [-100., -50., 0., 50., 100.] {
        k.post(vec3(x, 0., 288.), vec3(47., 9., 19.), WHITE);
        k.post(
            vec3(x, 0., 278.4),
            vec3(39., 8., 0.4),
            Paint::new(look::SHUTTER, [100, 108, 111]),
        );
        k.post(
            vec3(x, 9., 288.),
            vec3(49., 0.6, 21.),
            Paint::new(look::IRON, [193, 196, 185]),
        );
    }
    // The fence follows the ends of the runway, clear of the approach.
    for side in [-1., 1.] {
        let x = side * 512.;
        for i in 0..=16 {
            k.post(
                vec3(x, 0., 163. + 5. * i as f32),
                vec3(0.1, 1.9, 0.1),
                STEEL,
            );
        }
        for y in [0.2, 1.1, 1.85] {
            k.post(vec3(x, y, 203.), vec3(0.08, 0.08, 80.), STEEL);
        }
    }
}

// A strip of pavement or paint between two points on the airfield.
fn strip(k: &mut Kit<'_>, a: Vec2, b: Vec2, w: f32, y: f32, paint: Paint) {
    let n = (b - a).normalize().perp() * w * 0.5;
    k.face(
        [a - n, b - n, b + n, a + n].map(|p| vec3(p.x, y, p.y)),
        Vec3::Y,
        1.,
        paint,
    );
}

fn runway(k: &mut Kit<'_>) {
    let k = &mut k.at(vec3(0., 0., 219.), 0.);
    k.level([-507., -23., 507., 23.], 0.05, 1., TAR);
    k.level(
        [-492., -19., 492., 19.],
        0.06,
        1.,
        Paint::new(look::CONCRETE, [63, 65, 66]).with([2, 0, 0]),
    );
    for i in -16..=16 {
        let x = i as f32 * 26.;
        k.level([x - 7., -0.52, x + 7., 0.52], 0.085, 1., WHITE);
    }
    for s in [-1., 1.] {
        let z = s * 18.;
        k.level([-492., z - 0.38, 492., z + 0.38], 0.08, 1., WHITE);
        for i in -24..=24 {
            k.post(
                vec3(i as f32 * 20., 0.07, s * 20.),
                vec3(0.42, 0.28, 0.42),
                LIGHT,
            );
        }
        let mut end = k.at(
            vec3(s * 489., 0., 0.),
            if s > 0. { 0. } else { std::f32::consts::PI },
        );
        end.level([-1., -18., 0., 18.], 0.09, 1., WHITE);
        for i in 0..10 {
            let z = (i as f32 - 4.5) * 3.2;
            end.level([-21., z - 0.85, -4., z + 0.85], 0.09, 1., WHITE);
        }
        for side in [-1., 1.] {
            for (x, w, l) in [
                (-73., 1.6, 13.),
                (-122., 4., 28.),
                (-178., 1.6, 13.),
                (-234., 1.6, 13.),
            ] {
                end.level(
                    [
                        x - l * 0.5,
                        10. * side - w * 0.5,
                        x + l * 0.5,
                        10. * side + w * 0.5,
                    ],
                    0.09,
                    1.,
                    WHITE,
                );
            }
        }
        // Runway identifiers read from each approach, 09 west and 27 east.
        let digits = if s > 0. { [0x3f, 0x6f] } else { [0x5b, 0x07] };
        for (j, bits) in digits.into_iter().enumerate() {
            let z = j as f32 * 9. - 7.5;
            for (i, [x, y, w, h]) in [
                [-49., 0., 1.5, 6.],
                [-49., 4.6, 11., 1.4],
                [-38., 4.6, 11., 1.4],
                [-28.5, 0., 1.5, 6.],
                [-38., 0., 11., 1.4],
                [-49., 0., 11., 1.4],
                [-38.75, 0., 1.5, 6.],
            ]
            .into_iter()
            .enumerate()
            {
                if bits & (1 << i) != 0 {
                    end.level([x, z + y, x + w, z + y + h], 0.09, 1., WHITE);
                }
            }
        }
    }
}

fn apron(k: &mut Kit<'_>) {
    k.level([-396., 45., 326., 148.], 0.03, 1., SLAB);
    k.level([-453., 147., 453., 164.], 0.035, 1., TAR);
    k.level([-453., 155., 453., 155.5], 0.07, 1., GOLD);
    for s in [-1., 1.] {
        for (x, bend) in [(353., -57.), (191., 0.), (70., -50.)] {
            let a = vec2(x * s, 156.);
            let b = vec2((x + bend) * s, 208.);
            strip(k, a, b, 15., 0.043, TAR);
            strip(k, a, b, 0.48, 0.073, GOLD);
            for i in 0..4 {
                let c = a.lerp(b, 0.50 + i as f32 * 0.025);
                let n = (b - a).normalize().perp() * 7.;
                strip(k, c - n, c + n, 0.35, 0.078, GOLD);
            }
        }
        // Sweeping turn at either end of the parallel taxiway.
        let mut prev = vec2(s * 453., 155.5);
        for i in 1..=12 {
            let angle = i as f32 * std::f32::consts::FRAC_PI_2 / 12.;
            let next = vec2(s * (453. + 28. * angle.sin()), 183.5 - 28. * angle.cos());
            let d = (next - prev).normalize();
            strip(k, prev - d, next + d, 15., 0.046, TAR);
            strip(k, prev, next, 0.52, 0.082, GOLD);
            prev = next;
        }
        strip(k, prev, vec2(s * 481., 202.), 15., 0.048, TAR);
        strip(k, prev, vec2(s * 481., 200.), 0.52, 0.082, GOLD);
    }
    // Service lane behind the stands and hatched equipment clearance zones.
    k.level([-395., 129., 325., 136.], 0.044, 1., TAR);
    for z in [129., 135.7] {
        k.level([-395., z, 325., z + 0.3], 0.052, 1., WHITE);
    }
    for i in -39..32 {
        let x = i as f32 * 10.;
        k.level([x, 132.35, x + 5., 132.65], 0.055, 1., WHITE);
    }
    k.level([-392., 126., 322., 126.55], 0.055, 1., RED);
    for i in -7..=6 {
        let x = i as f32 * 49.;
        k.level([x - 0.27, 83., x + 0.27, 155.], 0.063, 1., GOLD);
        for j in 0..7 {
            let z = 86. + j as f32 * 2.;
            strip(k, vec2(x + 14., z), vec2(x + 20., z + 6.), 0.35, 0.057, RED);
        }
        for z in [84., 88., 92.] {
            k.level([x - 3., z, x + 3., z + 0.38], 0.068, 1., GOLD);
        }
        for side in [-1., 1.] {
            let a = x + side * 21.;
            strip(k, vec2(a, 78.), vec2(a, 118.), 0.42, 0.06, WHITE);
            strip(
                k,
                vec2(a, 118.),
                vec2(a - side * 8., 126.),
                0.42,
                0.06,
                WHITE,
            );
        }
        if i % 2 == 0 {
            k.post(vec3(x + 22., 0., 72.), vec3(0.45, 21., 0.45), STEEL);
            k.post(vec3(x + 22., 21., 72.), vec3(5., 0.6, 1.), STEEL);
            let flood = Lamp::new(vec3(x + 22., 21.2, 73.), Lamp::WHITE * 26., 75.);
            k.glows(Lamp { cone: Some((vec3(0., -0.55, 0.83), 1.05)), haze: 1., ..flood });
            for j in -2..=2 {
                k.post(
                    vec3(x + 22. + j as f32, 21., 72.55),
                    vec3(0.78, 0.52, 0.2),
                    LIGHT,
                );
            }
        }
    }
}

fn terminal(k: &mut Kit<'_>, lot: &Lot) {
    let mut dice = Dice::new(lot.seed);
    let style = Style::tiled(&dice, &lot.manner);
    let masonry = style.masonry;
    k.level([-307., 0., 180., 49.], 0.025, 1., SLAB);
    k.level([-290., 0., 165., 9.], 0.04, 1., TAR);
    // Join the curbside lane to the boulevard at either end.
    for x in [-280., 151.] {
        k.face(
            [
                vec3(x - 7., -0.13, -3.6),
                vec3(x + 7., -0.13, -3.6),
                vec3(x + 7., 0.05, 1.),
                vec3(x - 7., 0.05, 1.),
            ],
            Vec3::Y,
            1.,
            TAR,
        );
    }
    for x in [-94., 0., 94.] {
        for i in -5..=5 {
            let a = x + i as f32 * 0.85;
            k.level([a, 0., a + 0.44, 9.], 0.07, 1., WHITE);
        }
    }
    for i in -16i32..=9 {
        let x = i as f32 * 17.;
        k.level([x, 4., x + 8., 4.35], 0.06, 1., WHITE);
    }

    // A long glass concourse connects the domestic and international halls:
    // arrivals below, the gates above.
    k.post(vec3(-49., 0., 53.), vec3(486., 9., 24.), glass(4.4, joinery::HALL));
    for y in [0.1, 4.4, 8.8] {
        k.post(vec3(-49., y, 53.), vec3(487., 0.65, 25.), WHITE);
    }
    for i in -29..=19 {
        k.post(vec3(i as f32 * 10., 0., 65.2), vec3(0.58, 9., 0.65), STEEL);
    }
    for i in -6..=3 {
        jet_bridge(&mut k.at(vec3(i as f32 * 49. + 14., 0., 65.), -0.50));
    }
    // Staggered pavilions use the same carved eaves and tiled hips as the homes.

    for (x, hx, front, high) in [
        (-244., 41., 22., 9.),
        (-168., 35., 17., 11.),
        (-99., 34., 21., 9.),
        (0., 65., 14., 12.),
        (97., 32., 19., 10.),
        (153., 24., 25., 8.),
    ] {
        let style = Style::tiled(&dice.fork((x + 300.) as u32), &lot.manner);
        let mid = (front + 46.) * 0.5;
        let hz = mid - front;
        k.post(
            vec3(x, 0., mid),
            vec3(hx * 2., high, hz * 2.),
            glass(high, joinery::CHECK_IN),
        );
        let hall = &mut k.at(vec3(x, 0., mid), 0.);
        hall.balinese_roof(
            vec2(hx + 1.2, hz + 3.),
            vec2(hx, hz),
            high,
            &mut dice,
            &style,
        );
        if x == 0. {
            hall.at(vec3(0., 19., 0.), 0.).post(
                Vec3::ZERO,
                vec3(75., 6., 12.),
                glass(6., joinery::CHECK_IN),
            );
            hall.balinese_roof(vec2(42., 9.), vec2(37.5, 6.), 25., &mut dice, &style);
        }
        let count = (hx / 3.).round() as usize;
        for i in 0..=count {
            let u = x - hx + 1. + (2. * hx - 2.) * i as f32 / count as f32;
            k.pillar(
                vec3(u, 0., front - 1.),
                Vec2::splat(0.42),
                high,
                &masonry,
                0.,
            );
            for foot in [-0.86, 0.86].map(|offset| vec3(u + offset, 0., front - 0.3)) {
                k.firm_post(foot, [0.2, high]);
                if k.sees(1.) {
                    k.post(foot, vec3(0.14, high, 0.22), style.wood);
                }
            }
        }
        let canopy = &mut k.at(vec3(x, 0., (front + 5.) * 0.5), 0.);
        canopy.balinese_roof(
            vec2(hx, (front - 5.) * 0.5 + 1.),
            vec2(hx - 1., (front - 5.) * 0.5 - 1.),
            5.35,
            &mut dice,
            &style,
        );
        for i in 0..=count / 2 {
            let u = x - hx + 1. + (2. * hx - 2.) * i as f32 / (count / 2) as f32;
            k.pillar(vec3(u, 0., 10.), Vec2::splat(0.31), 5.4, &masonry, 0.);
        }
    }
    // Their eaves overlap a little, so neighbours lie at different heights.
    for (x, hx, eaves) in [
        (-248., 44., 9.5),
        (-147., 57., 9.52),
        (-31., 59., 9.5),
        (80., 52., 9.52),
        (163., 31., 9.5),
    ] {
        let style = Style::tiled(&dice.fork((x + 400.) as u32), &lot.manner);
        let wing = &mut k.at(vec3(x, 0., 56.), 0.);
        wing.balinese_roof(
            vec2(hx + 0.2, 12.),
            vec2(hx - 1., 9.),
            eaves,
            &mut dice,
            &style,
        );
    }
    for x in [-275., 182.] {
        k.at(vec3(x, 0., 12.), 0.).split_gate(9., 12., &masonry);
    }
    k.national_flag(vec3(165., 0., 4.), 15.);
}

// A bridge from the upper floor of the concourse down to the door of an
// aeroplane: a rotunda on a column, a ribbed tunnel with a band of windows,
// wheels under its far end, and a cab with bellows.
fn jet_bridge(k: &mut Kit<'_>) {
    let skin = Paint::new(look::IRON, [214, 216, 210]).aged(0.15);
    let tinted = Paint::new(look::PAINT, [26, 34, 38]).with([220, 0, 0]);
    let rubber = Paint::new(look::PAINT, [22, 22, 22]);
    let round = k.round(20);
    k.tube(
        &[vec3(0., 0., 2.2), vec3(0., 4.7, 2.2)],
        &[0.45, 0.45],
        k.sides(12),
        STEEL,
    );
    k.lathe(
        vec3(0., 4.6, 2.2),
        &[(2.3, 0.), (2.3, 0.25), (2.25, 0.3), (2.25, 3.2), (2.35, 3.3), (2.35, 3.5), (0., 3.62)],
        round,
        WHITE,
    );
    k.lathe(
        vec3(0., 5.65, 2.2),
        &[(2.27, 0.), (2.27, 0.6)],
        round,
        tinted,
    );
    let (from, to) = (vec3(0., 6.25, 4.2), vec3(0., 5.25, 18.));
    k.beam(from, to, 3.0, 2.9, skin);
    k.beam(
        from + Vec3::Y * 0.4,
        to + Vec3::Y * 0.4,
        3.06,
        0.6,
        tinted,
    );
    for y in [-1.47, 1.47] {
        k.beam(
            from + Vec3::Y * y,
            to + Vec3::Y * y,
            3.08,
            0.12,
            WHITE,
        );
    }
    for side in [-1., 1.] {
        k.beam(
            vec3(side * 1.1, 0.7, 15.6),
            vec3(side * 1.1, 3.9, 15.6),
            0.34,
            0.34,
            STEEL,
        );
        wheel(k, vec3(side * 1.18, 0.45, 15.6), 0.45, 0.42, rubber);
    }
    k.post(vec3(0., 0.3, 15.6), vec3(2.2, 0.55, 1.1), STEEL);
    k.beam(vec3(-1.1, 2.4, 15.6), vec3(1.1, 2.4, 15.6), 0.25, 0.25, STEEL);
    k.post(vec3(0., 3.65, 19.6), vec3(4.4, 3.3, 3.4), WHITE);
    k.post(vec3(0., 6.95, 19.6), vec3(4.6, 0.18, 3.6), STEEL);
    k.post(vec3(0., 4.85, 18.1), vec3(4.42, 0.55, 0.6), tinted);
    let bellows = Paint::new(look::PAINT, [58, 60, 62]);
    for i in 0..4 {
        k.post(
            vec3(0., 3.95, 21.35 + i as f32 * 0.16),
            vec3(3.3 - i as f32 * 0.1, 2.4 - i as f32 * 0.06, 0.12),
            if i % 2 == 0 { bellows } else { rubber },
        );
    }
}

// A wheel whose axle runs along x, with both of its sides closed.
fn wheel(k: &mut Kit<'_>, centre: Vec3, radius: f32, width: f32, paint: Paint) {
    let sides = k.sides(14);
    let half = Vec3::X * width * 0.5;
    k.tube(&[centre - half, centre + half], &[radius, radius], sides, paint);
    for side in [-1., 1.] {
        let rim: Vec<Vec3> = (0..sides)
            .map(|i| {
                let angle = i as f32 / sides as f32 * std::f32::consts::TAU;
                centre + half * side + vec3(0., angle.cos(), angle.sin()) * radius
            })
            .collect();
        k.fan(&rim, Vec3::X * side, 0.8, paint);
    }
}

fn tower(k: &mut Kit<'_>) {
    let grey = Paint::new(look::CONCRETE, [181, 177, 166]);
    k.post(vec3(0., 0., 0.), vec3(24., 5., 17.), grey);
    k.post(vec3(0., 5., 0.), vec3(25., 0.6, 18.), WHITE);
    let shaft = [(0., 5.8), (10., 4.8), (32., 3.9), (36., 7.8), (37., 8.4)];
    let ring = |k: &mut Kit<'_>, a: (f32, f32), b: (f32, f32), paint| {
        k.tube(
            &[vec3(0., a.0, 0.), vec3(0., b.0, 0.)],
            &[a.1, b.1],
            12,
            paint,
        );
    };
    for pair in shaft.windows(2) {
        ring(k, pair[0], pair[1], WHITE);
    }
    ring(k, (37., 8.5), (38., 8.5), STEEL);
    ring(
        k,
        (38., 6.5),
        (43., 8.),
        Paint::new(look::PAINT, [46, 83, 92]).with([210, 0, 0]),
    );
    ring(k, (43., 8.6), (44., 8.6), WHITE);
    ring(k, (44., 8.6), (45.5, 2.), STEEL);
    for i in 0..12 {
        let v = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.);
        let p = |r, y| vec3(v.x * r, y, v.y * r);
        k.beam(p(6.55, 38.), p(8.05, 43.), 0.25, 0.25, WHITE);
        k.beam(p(4.9, 10.), p(4., 32.), 0.36, 0.42, STEEL);
        k.post(p(6., 44.), vec3(0.14, 3., 0.14), WHITE);
    }
    k.post(vec3(0., 45., 0.), vec3(0.45, 8., 0.45), RED);
    k.post(
        vec3(0., 53., 0.),
        vec3(0.6, 0.5, 0.6),
        Paint::new(look::LAMP, [255, 22, 12]),
    );
    k.post(vec3(0., 48., 0.), vec3(7., 1.2, 0.6), WHITE);
}

pub fn parking(k: &mut Kit<'_>, lot: &Lot) {
    let concrete = Paint::new(look::CONCRETE, [149, 152, 154]).with([3, 0, 0]);
    k.yard(lot, concrete);
    let half = lot.width * 0.5;
    if lot.depth < 25. || half < 22. {
        return;
    }
    let path = Paint::new(look::PAVERS, [173, 86, 65]);
    let curb = Paint::new(look::CONCRETE, [212, 211, 194]);
    for side in [-1., 1.] {
        let x = side * (half - 6.);
        k.ramp(lot, x - 4., x + 4.);
        k.level(
            [x - 4., -1.65, x + 4., 0.],
            lot.street - lot.level,
            1.,
            concrete,
        );
        for j in 0..10 {
            let u = x - 3.8 + j as f32 * 0.78;
            k.level([u, 0.2, u + 0.42, 2.6], 0.035, 1., WHITE);
        }
    }
    for z in [0., lot.depth - 2.6] {
        k.post(
            vec3(0., 0., z + 1.3),
            vec3(lot.width - 21.02, 0.11, 2.5),
            path,
        );
        for dz in [0.1, 2.5] {
            k.post(vec3(0., 0., z + dz), vec3(lot.width - 21., 0.14, 0.2), curb);
        }
    }
    let mut z = 3.2;
    while z + 16.5 <= lot.depth - 2.6 {
        let mut x = 11. - half;
        while x + 20. < half - 10. {
            if z < 4. && x <= 0. && x + 20.6 > 0. {
                crate::dewata::monument(&mut k.at(vec3(x + 9., 0., z + 4.5), 0.));
                // Where one waits, with the name of the island behind.
                for side in [-8.3, 8.3] {
                    k.prop(crate::Prop::Bench, vec3(x + 9. + side, 0.11, 1.75), std::f32::consts::PI);
                }
                x += 20.6;
                continue;
            }
            // The stand of rental.rs takes the place of the first ones beside the letters.
            let bays = if z < 4. && x > 0. && x <= 20.6 { 0..0 } else { 0..7 };
            for j in bays.clone() {
                let a = x + 2.75 * j as f32;
                for offset in [0., 0.21] {
                    k.level(
                        [a + offset, z, a + offset + 0.085, z + 10.],
                        0.024,
                        1.,
                        WHITE,
                    );
                }
                if j < 6 {
                    for dz in [4.2, 5.8] {
                        k.post(vec3(a + 1.5, 0., z + dz), vec3(1.65, 0.14, 0.22), curb);
                    }
                }
            }
            if !bays.is_empty() {
                k.level([x, z + 4.94, x + 16.8, z + 5.06], 0.03, 1., WHITE);
            }
            island(&mut k.at(vec3(x + 18.55, 0., z + 5.), 0.), curb);
            let mid = vec2(x + 9., z + 13.2);
            let forward = if z < 10. { Vec2::X } else { Vec2::NEG_X };
            strip(k, mid - forward * 1.6, mid + forward, 0.25, 0.03, WHITE);
            for side in [-1., 1.] {
                strip(
                    k,
                    mid + forward,
                    mid + Vec2::Y * side * 0.7,
                    0.25,
                    0.04,
                    WHITE,
                );
            }
            x += 20.6;
        }
        z += 16.5;
    }
}

fn island(k: &mut Kit<'_>, curb: Paint) {
    let soil = Paint::new(look::EARTH, [73, 55, 42]);
    let outline = |i: usize, r: f32| {
        let angle = (i / 5) as f32 * std::f32::consts::FRAC_PI_2
            + (i % 5) as f32 * std::f32::consts::FRAC_PI_8;
        let centre = [
            vec2(0.65, 4.),
            vec2(-0.65, 4.),
            vec2(-0.65, -4.),
            vec2(0.65, -4.),
        ][i / 5];
        let a = centre + Vec2::from_angle(angle) * r;
        vec3(a.x, 0.19, a.y)
    };
    for i in 0..20 {
        let j = (i + 1) % 20;
        let (a, b, c, d) = (
            outline(i, 1.),
            outline(j, 1.),
            outline(j, 0.79),
            outline(i, 0.79),
        );
        k.face([a, b, c, d], Vec3::Y, 1., curb);
        k.face(
            [a, b, b - Vec3::Y * 0.2, a - Vec3::Y * 0.2],
            (b - a).cross(Vec3::Y),
            1.,
            curb,
        );
        k.tri([c, d, Vec3::Y * 0.19], Vec3::Y, 1., soil);
    }
    k.plant("coconut_palm", vec3(0., 0.18, -2.6), 0.72, 74);
    for i in 0..12 {
        let z = i as f32 * 0.73 - 4.;
        k.plant(
            if i % 3 == 0 { "calathea" } else { "shrub" },
            vec3(if i % 2 == 0 { 0.6 } else { -0.6 }, 0.18, z),
            0.52,
            i,
        );
    }
    k.post(vec3(0., 0., 3.), vec3(0.48, 0.62, 0.48), curb);
    k.post(vec3(0., 0., 3.), vec3(0.14, 5., 0.14), STEEL);
    k.post(vec3(0., 5., 3.), vec3(2., 0.18, 0.38), STEEL);
    for x in [-0.76, 0.76] {
        k.post(vec3(x, 4.9, 3.), vec3(0.45, 0.1, 0.34), LIGHT);
    }
    k.glows(Lamp { haze: 1., ..Lamp::new(vec3(0., 4.8, 3.), Lamp::WHITE * 11., 17.) });
}
