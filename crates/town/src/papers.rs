//! Papers that people hold and write on: the form of the scooter rental, the ticket for the
//! boat, and the cards with names at the arrivals. They are meshes of their own that whoever
//! holds them moves about, in metres, with x to the right and y up.

use glam::{Mat4, Vec2, Vec3, vec2, vec3};

use crate::handwriting::Writing;
use crate::lettering::{Hand, width};
use crate::mesh::{Corner, Detail, Kit, Mesh, Paint, look};

const PAPER: Paint = Paint::new(look::PAINT, [240, 238, 230]).with([12, 0, 0]).aged(0.0);
const PRINT: Paint = Paint::new(look::PAINT, [30, 30, 34]).with([10, 0, 0]).aged(0.0);

/// A sheet of the form is this wide and this high.
const SHEET: Vec2 = vec2(0.21, 0.297);
/// How high the paper lies above the back of its clipboard, and print and ink above the paper.
const LIFT: f32 = 0.0042;
const PRINTED: f32 = 0.0002;
const WRITTEN: f32 = 0.0004;
/// Where the name begins on the paper, from its upper left corner, and how high a small letter is.
const NAME: Vec2 = vec2(0.075, 0.1075);
const SMALL: f32 = 0.0054;

impl Mesh {
    /// Adds the triangles of another one, such as a paper, whose own frame `now` turns into that
    /// of this one.
    pub fn put(&mut self, other: &Self, now: Mat4) {
        let first = self.corners.len() as u32;
        self.corners.extend(other.corners.iter().map(|it| {
            let [x, y, z, open] = it.normal;
            let out = now.transform_vector3(vec3(f32::from(x), f32::from(y), f32::from(z))).normalize_or(Vec3::Y) * 127.0;
            let normal = [out.x.round() as i8, out.y.round() as i8, out.z.round() as i8, open];
            Corner { position: now.transform_point3(it.position.into()).to_array(), normal, ..*it }
        }));
        self.indices.extend(other.indices.iter().map(|it| it + first));
        self.small.extend(other.small.iter().map(|it| it + first));
        self.panes.extend(other.panes.iter().map(|it| it + first));
    }
}

/// A kit without a place: its x runs to the right, y up, and z away from whoever looks.
pub(crate) fn loose(mesh: &mut Mesh) -> Kit<'_> {
    Kit::new(mesh, Detail::Near, Vec3::ZERO, vec2(0.0, -1.0))
}

/// A word that shines, such as a name on the screen of a phone. Its capitals are so high, its
/// middle lies on the origin, x runs to the left of whoever reads it, and it looks along z.
pub fn bright_word(text: &str, high: f32, colour: [u8; 3]) -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0));
    let paint = Paint::new(look::LAMP, colour).aged(0.0).with([1, 0, 0]);
    kit.centred(Hand::Print, text, [high, 1.0], &|it| vec3(-it.x, it.y - 0.36 * high, 0.0), Vec3::Z, paint);
    mesh
}

/// The form of the scooter rental on its clipboard, lying on a table: its upper edge points to
/// -z, its middle lies above the origin, and one reads it from +z. His name appears stroke by
/// stroke as `written` goes from 0 to 1.
pub fn form(written: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = loose(&mut mesh);
    clipboard(&mut kit);
    printed(&mut kit);
    name().draw(&mut kit, written, &|it| sheet(on_sheet(it), WRITTEN));
    mesh
}

/// Where the tip of the pen is on that form, a little above the paper between two strokes.
pub fn form_pen(written: f32) -> Vec3 {
    let (at, up) = name().tip(written);
    on_table(on_sheet(at)) + Vec3::Y * up
}

/// From the paper's upper left corner, in metres to the right and down, to the axes of the kit.
fn sheet(at: Vec2, lift: f32) -> Vec3 {
    vec3(at.x - 0.5 * SHEET.x, LIFT + lift, 0.5 * SHEET.y - at.y)
}

/// The same in the axes of the mesh.
fn on_table(at: Vec2) -> Vec3 {
    let it = sheet(at, WRITTEN + 0.0001);
    vec3(it.x, it.y, -it.z)
}

fn clipboard(kit: &mut Kit<'_>) {
    let board = Paint::new(look::WOOD, [122, 80, 48]).aged(0.35);
    let steel = Paint::new(look::PAINT, [176, 178, 180]).with([215, 0, 0]).aged(0.1);
    let half = 0.5 * SHEET + vec2(0.012, 0.0);
    let (top, foot) = (0.5 * SHEET.y + 0.032, -0.5 * SHEET.y - 0.008);
    kit.block(vec3(-half.x, 0.0, foot), vec3(half.x, 0.003, top), board);
    kit.block(vec3(-0.5 * SHEET.x, 0.003, -0.5 * SHEET.y), vec3(0.5 * SHEET.x, LIFT, 0.5 * SHEET.y), PAPER);
    // The clip: a plate that presses on the paper, and the roll of its spring.
    let edge = 0.5 * SHEET.y;
    kit.block(vec3(-0.062, 0.003, edge - 0.012), vec3(0.062, 0.0085, edge + 0.022), steel);
    kit.block(vec3(-0.03, 0.0085, edge - 0.004), vec3(0.03, 0.0115, edge + 0.018), steel.shaded(0.9));
    kit.tube(&[vec3(-0.056, 0.0115, edge + 0.02), vec3(0.056, 0.0115, edge + 0.02)], &[0.0045], 10, steel);
    for x in [-0.05, 0.05] {
        kit.lathe(vec3(x, 0.0085, edge + 0.006), &[(0.0042, 0.0), (0.0036, 0.0016), (0.0, 0.0019)], 12, steel.shaded(0.75));
    }
}

/// What is printed on the sheet.
fn printed(kit: &mut Kit<'_>) {
    let grey = Paint { colour: [96, 98, 104], ..PRINT };
    let red = Paint { colour: [176, 40, 32], ..PRINT };
    let mut line = |hand: Hand, text: &str, size: f32, from: Vec2, paint: Paint| {
        kit.text(hand, text, size, &|it| sheet(from + vec2(it.x, -it.y), PRINTED), Vec3::Y, paint);
    };
    line(Hand::Heavy, "NYOMAN RENTAL", 0.0135, vec2(0.018, 0.036), red);
    line(Hand::Print, "Sewa Motor  -  Scooter Rent", 0.0058, vec2(0.0185, 0.0445), PRINT);
    line(Hand::Print, "Parkir Bandara Nirwana, depan Kedatangan", 0.0042, vec2(0.0185, 0.0505), grey);
    line(Hand::Print, "No.", 0.0046, vec2(0.157, 0.036), PRINT);
    line(Hand::Marker, "0417", 0.0078, vec2(0.166, 0.0362), Paint { colour: [150, 34, 30], ..PRINT });
    line(Hand::Heavy, "FORMULIR SEWA", 0.0072, vec2(0.0185, 0.072), PRINT);
    line(Hand::Print, "RENTAL FORM", 0.0052, vec2(0.086, 0.072), grey);
    for (index, (label, other)) in [("Nama", "Name"), ("Asal", "From"), ("Tanggal", "Date"), ("Motor", "Scooter")].into_iter().enumerate() {
        let y = 0.1075 + 0.0185 * index as f32;
        line(Hand::Heavy, label, 0.0058, vec2(0.0185, y), PRINT);
        line(Hand::Print, other, 0.0040, vec2(0.046, y), grey);
        line(Hand::Print, ":", 0.0062, vec2(0.0655, y), PRINT);
    }
    for (index, text) in ["Helm / helmet", "Jas hujan / raincoat", "Bensin penuh / full tank"].into_iter().enumerate() {
        line(Hand::Print, text, 0.0045, vec2(0.028, 0.1865 + 0.0078 * index as f32), PRINT);
    }
    for (index, text) in [
        "1. Motor kembali sebelum jam 20.00.",
        "2. Wajib pakai helm. Always wear the helmet.",
        "3. Jangan masuk sawah. Keep out of the rice.",
        "4. Hilang kunci, ganti. You lose the key, you pay.",
    ]
    .into_iter()
    .enumerate()
    {
        line(Hand::Print, text, 0.0038, vec2(0.0185, 0.2205 + 0.0062 * index as f32), grey);
    }
    line(Hand::Heavy, "Tanda tangan", 0.0050, vec2(0.128, 0.2385), PRINT);
    line(Hand::Print, "Signature", 0.0038, vec2(0.128, 0.2435), grey);
    line(Hand::Print, "Terima kasih, hati-hati di jalan!", 0.0046, vec2(0.0185, 0.281), red);

    let mut rule = |from: Vec2, to: Vec2, wide: f32, paint: Paint| {
        let aside = (to - from).perp().normalize_or(Vec2::Y) * 0.5 * wide;
        let places = [from - aside, from + aside, to + aside, to - aside].map(|it| sheet(it, PRINTED));
        kit.face(places, Vec3::Y, 1.0, paint);
    };
    rule(vec2(0.0185, 0.0555), vec2(0.1915, 0.0555), 0.0009, red);
    for row in 0..4 {
        let y = 0.1097 + 0.0185 * row as f32;
        rule(vec2(0.070, y), vec2(0.1915, y), 0.0004, grey);
    }
    // Boxes to tick, and the one for the signature.
    let mut frame = |[x0, y0, x1, y1]: [f32; 4]| {
        for (a, b) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))] {
            rule(a.into(), b.into(), 0.0004, PRINT);
        }
    };
    for row in 0..3 {
        let y = 0.1865 + 0.0078 * row as f32;
        frame([0.0185, y - 0.0040, 0.0229, y + 0.0004]);
    }
    frame([0.126, 0.2465, 0.1915, 0.2745]);
}

/// How he writes his name. It leans to the right, and its line climbs a little.
fn name() -> Writing {
    const STROKES: [&[(f32, f32)]; 6] = [
        // The stem of the R, then all from its bow to the end of the f.
        &[(0.22, 2.12), (0.13, 1.35), (0.04, 0.6), (0.0, -0.06)],
        &[
            (0.02, 1.82), (0.34, 2.18), (0.82, 2.22), (1.12, 1.92), (1.04, 1.48), (0.66, 1.14), (0.20, 1.04), (0.54, 0.84), (0.86, 0.38),
            (1.16, 0.04), (1.46, 0.10), (1.72, 0.52), (2.02, 0.96), (2.28, 0.90), (2.02, 1.00), (1.74, 0.74), (1.66, 0.32), (1.84, 0.02),
            (2.12, 0.16), (2.32, 0.60), (2.38, 0.94), (2.34, 0.42), (2.48, 0.04), (2.72, 0.16), (3.00, 0.74), (3.26, 1.60), (3.28, 2.14),
            (3.08, 2.20), (2.98, 1.62), (2.92, 0.70), (2.84, -0.36), (2.68, -0.86), (2.52, -0.62),
        ],
        // Its bar runs on into the next letters.
        &[
            (2.62, 0.86), (3.02, 0.90), (3.44, 0.94), (3.84, 0.98), (4.04, 0.88), (3.78, 1.00), (3.50, 0.74), (3.42, 0.32), (3.60, 0.02),
            (3.88, 0.18), (4.06, 0.60), (4.12, 0.92), (4.08, 0.40), (4.22, 0.04), (4.46, 0.14), (4.78, 0.48), (4.96, 0.82), (4.82, 1.02),
            (4.60, 0.80), (4.56, 0.34), (4.76, 0.02), (5.08, 0.16), (5.38, 0.90), (5.60, 1.80), (5.56, 2.24), (5.38, 2.10), (5.30, 1.30),
            (5.32, 0.40), (5.48, 0.02), (5.76, 0.16),
        ],
        &[(7.02, 2.06), (6.94, 1.30), (6.86, 0.60), (6.80, -0.10)],
        &[(6.74, 1.72), (7.06, 2.14), (7.56, 2.24), (7.92, 1.96), (7.86, 1.50), (7.48, 1.14), (6.98, 1.02)],
        &[
            (7.92, 0.34), (8.22, 0.50), (8.44, 0.82), (8.30, 1.02), (8.08, 0.80), (8.04, 0.34), (8.24, 0.02), (8.56, 0.16), (8.88, 0.92),
            (9.10, 1.82), (9.06, 2.26), (8.88, 2.12), (8.80, 1.30), (8.82, 0.40), (8.98, 0.02), (9.22, 0.18), (9.52, 0.96), (9.74, 1.88),
            (9.70, 2.34), (9.52, 2.18), (9.44, 1.32), (9.46, 0.40), (9.62, 0.02), (9.90, 0.18), (10.18, 0.78), (10.46, 1.00), (10.20, 0.94),
            (10.02, 0.52), (10.16, 0.08), (10.50, 0.06), (10.78, 0.46), (10.72, 0.90), (10.46, 1.00), (10.62, 0.80), (11.00, 0.78), (11.46, 0.94),
        ],
    ];
    Writing::new(STROKES, |x, y| vec2(x + 0.20 * y, y + 0.022 * x + 0.05 * (0.9 * x).sin()))
}

fn on_sheet(at: Vec2) -> Vec2 {
    NAME + vec2(at.x, -at.y) * SMALL
}

/// A ticket is this wide and this high.
const TICKET: Vec2 = vec2(0.150, 0.062);

/// The ticket for the boat, a strip of thin paper off a pad. It stands upright with its middle at
/// the origin, and its print looks to +z. Its right half is folded so many degrees towards
/// whoever reads it. There is no date on it.
pub fn ticket(folded: f32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = loose(&mut mesh);
    let paper = Paint { colour: [236, 212, 140], ..PAPER };
    let back = Paint { colour: [226, 206, 150], ..PAPER };
    let turn = Vec2::from_angle(folded.clamp(0.0, 180.0).to_radians());
    // Where a place on the paper is, so far in front of it.
    let bent = |at: Vec2, right: bool, lift: f32| {
        // It has been in a hand, and is not quite flat until its halves lie on each other.
        let curl = 0.0016 * (at.x / 0.075).powi(2) * (0.5 + 0.5 * turn.x);
        if !right {
            return vec3(at.x, at.y, -lift - curl);
        }
        let (along, out) = (at.x, lift + curl);
        vec3(along * turn.x - out * turn.y, at.y, -(along * turn.y + out * turn.x) - 0.0005 * (1.0 - turn.x))
    };
    let half = 0.5 * TICKET;
    let way = |right: bool| if right { vec3(-turn.y, 0.0, -turn.x) } else { Vec3::NEG_Z };
    for right in [false, true] {
        // It has been torn off along little holes at its left edge.
        let at = |u: f32, v: f32| {
            let y = (v - 0.5) * TICKET.y;
            let torn = if right { 0.0 } else { 0.0007 * (y * 2300.0).sin() };
            let x = if right { half.x * u } else { (torn - half.x) * (1.0 - u) };
            vec2(x, y)
        };
        let rows = if right { 1 } else { 26 };
        kit.surface([5, rows], half, &|u, v| bent(at(u, v), right, 0.0), &|_| way(right), 1.0, paper);
        kit.surface([5, rows], half, &|u, v| bent(at(u, v), right, -0.0002), &|_| -way(right), 1.0, back);
    }
    let blue = Paint { colour: [28, 52, 112], ..PRINT };
    let red = Paint { colour: [178, 38, 32], ..PRINT };
    let mut line = |hand: Hand, text: &str, size: f32, from: Vec2, paint: Paint| {
        write(&mut kit, hand, text, size, &|it| bent(from + it, from.x + it.x > 0.0, PRINTED), paint);
    };
    line(Hand::Heavy, "TIKET KAPAL", 0.0066, vec2(-0.066, 0.0195), blue);
    line(Hand::Print, "Pelabuhan Macanraja", 0.0041, vec2(-0.0205, 0.0198), blue);
    line(Hand::Marker, "No. 004417", 0.0068, vec2(0.032, 0.0193), red);
    line(Hand::Heavy, "MACANRAJA - LOMBOK", 0.0113, vec2(-0.0660, 0.0008), blue);
    line(Hand::Print, "1 ORANG", 0.0076, vec2(-0.066, -0.0135), PRINT);
    line(Hand::Print, "sekali jalan / one way", 0.0046, vec2(-0.066, -0.0215), PRINT);
    line(Hand::Heavy, &format!("110{SIGN}"), 0.0190, vec2(0.0205, -0.0225), PRINT);
    for (y, wide) in [(0.0145, 0.0006), (-0.0050, 0.0004)] {
        for (from, to) in [(-0.066, 0.0), (0.0, 0.066)] {
            let right = from >= 0.0;
            let places = [(from, y), (to, y), (to, y + wide), (from, y + wide)].map(|it| bent(it.into(), right, PRINTED));
            kit.face(places, way(right), 1.0, blue);
        }
    }
    mesh
}

/// The pad that tickets are torn off: it lies there with their print up, to be read from +z, with
/// its origin in the middle of its back. At its left edge is the stub that stays, with a staple.
pub fn pad() -> Mesh {
    const HIGH: f32 = 0.011;
    const STUB: f32 = 0.022;
    let mut mesh = Mesh::default();
    let mut kit = Kit::new(&mut mesh, Detail::Near, Vec3::ZERO, vec2(0.0, 1.0));
    let half = 0.5 * TICKET;
    let paper = Paint { colour: [236, 212, 140], ..PAPER };
    let card = Paint::new(look::PLASTER, [150, 122, 88]).aged(0.15);
    // Seen from +z, with the axes of the kit: x to the left, z towards whoever reads it.
    let block = |kit: &mut Kit<'_>, x: [f32; 2], y: [f32; 2], paint: Paint| {
        kit.block_shaded(vec3(-x[1], y[0], -half.y), vec3(-x[0], y[1], half.y), paint, [0.85, 1.0], true);
    };
    block(&mut kit, [-half.x - STUB, half.x], [0.0, 0.0012], card);
    block(&mut kit, [-half.x - STUB, -half.x], [0.0012, HIGH + 0.0008], paper.shaded(0.96));
    block(&mut kit, [-half.x, half.x], [0.0012, HIGH], paper);
    let steel = Paint::new(look::PAINT, [150, 152, 154]).with([210, 0, 0]).aged(0.1);
    kit.tube(&[vec3(half.x + 0.012, HIGH + 0.0011, -0.008), vec3(half.x + 0.012, HIGH + 0.0011, 0.008)], &[0.0005], 5, steel);
    // The next ticket is the uppermost one.
    let lies = Mat4::from_translation(Vec3::Y * (HIGH + 0.0003)) * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    mesh.put(&ticket(0.0), lies);
    mesh
}

/// The sign for a thousand rusos, which none of the typefaces has.
const SIGN: char = '\u{20ad}';

/// Writes on something that looks to -z in the kit. The sign for the money is a K with two lines
/// through it that one only sees at its sides.
fn write(kit: &mut Kit<'_>, hand: Hand, text: &str, size: f32, at: &dyn Fn(Vec2) -> Vec3, paint: Paint) {
    let mut along = 0.0;
    for (index, part) in text.split(SIGN).enumerate() {
        if index > 0 {
            let (long, high) = (width(hand, "K") * size, 0.7 * size);
            // Its lines stick out, and must not touch what stands before it.
            along += 0.06 * size;
            kit.text(hand, "K", size, &|it| at(it + vec2(along, 0.0)), Vec3::NEG_Z, paint);
            for (x0, x1) in [(-0.06, 0.16), (0.62, 1.02)] {
                for (y0, y1) in [(0.35, 0.45), (0.56, 0.66)] {
                    let corner = |x: f32, y: f32| at(vec2(along + x * long, y * high));
                    kit.face([corner(x0, y0), corner(x1, y0), corner(x1, y1), corner(x0, y1)], Vec3::NEG_Z, 1.0, paint);
                }
            }
            along += long;
        }
        kit.text(hand, part, size, &|it| at(it + vec2(along, 0.0)), Vec3::NEG_Z, paint);
        along += width(hand, part) * size;
    }
}

/// How many different cards there are.
pub const CARDS: usize = 8;

/// A card that somebody holds up at the arrivals, 40 cm wide and 28 cm high. It stands upright
/// with its middle at the origin, and its name looks to +z.
pub fn name_card(index: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let mut kit = loose(&mut mesh);
    let half = vec2(0.20, 0.14);
    let brown = Paint::new(look::PLASTER, [176, 138, 94]).aged(0.2);
    let black = Paint::new(look::PAINT, [22, 23, 26]).with([150, 0, 0]).aged(0.0);
    let card = match index % CARDS {
        2 | 5 => brown,
        6 => black,
        _ => PAPER,
    };
    kit.block_shaded(vec3(-half.x, -half.y, 0.0), vec3(half.x, half.y, 0.003), card, [0.95, 1.0], true);
    let mut line = |hand: Hand, text: &str, size: f32, up: f32, tilt: f32, colour: [u8; 3]| {
        let turn = Vec2::from_angle(tilt);
        let at = |it: Vec2| (turn.rotate(it) + vec2(0.0, up)).extend(-0.0006);
        kit.centred(hand, text, [size, 0.36], &at, Vec3::NEG_Z, Paint { colour, ..PRINT });
    };
    let (ink, blue, red, green) = ([24, 24, 28], [24, 56, 160], [186, 34, 30], [22, 110, 70]);
    match index % CARDS {
        0 => {
            line(Hand::Marker, "MR.", 0.075, 0.045, 0.02, ink);
            line(Hand::Marker, "HENDERSON", 0.085, -0.055, 0.012, ink);
        }
        1 => {
            line(Hand::Print, "ULUKARANG CLIFF HOTEL", 0.021, 0.092, 0.0, [150, 112, 48]);
            line(Hand::Heavy, "Ms. Ingrid", 0.066, 0.012, 0.0, ink);
            line(Hand::Heavy, "Solberg", 0.066, -0.062, 0.0, ink);
        }
        2 => {
            line(Hand::Brush, "Familie", 0.10, 0.035, 0.035, ink);
            line(Hand::Brush, "VOGEL", 0.125, -0.085, 0.02, ink);
        }
        3 => {
            line(Hand::Print, "Mr.", 0.05, 0.068, 0.0, ink);
            line(Hand::Heavy, "SATO KENJI", 0.078, -0.018, 0.0, ink);
            line(Hand::Print, "Villa Canggala", 0.03, -0.095, 0.0, [90, 92, 98]);
        }
        4 => {
            line(Hand::Brush, "Selamat datang", 0.062, 0.072, 0.015, green);
            line(Hand::Marker, "ANIKA", 0.08, -0.008, -0.02, red);
            line(Hand::Marker, "& TOM", 0.08, -0.095, 0.02, blue);
        }
        5 => {
            line(Hand::Marker, "LUCAS", 0.12, 0.0, -0.03, [30, 28, 30]);
            line(Hand::Marker, "(surf camp)", 0.045, -0.085, -0.02, [30, 28, 30]);
        }
        6 => {
            line(Hand::Print, "Olivia", 0.075, 0.028, 0.0, [240, 240, 236]);
            line(Hand::Print, "Marchetti", 0.075, -0.06, 0.0, [240, 240, 236]);
        }
        _ => {
            line(Hand::Heavy, "YOGA RETREAT", 0.052, 0.062, 0.0, [146, 74, 132]);
            line(Hand::Brush, "Padma Group", 0.075, -0.022, 0.01, ink);
            line(Hand::Print, "8 orang / 8 guests", 0.03, -0.098, 0.0, [90, 92, 98]);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handwriting::INK;

    #[test]
    fn the_name_appears_little_by_little_and_stays_on_its_line() {
        let count = |written: f32| form(written).triangles();
        let steps: Vec<usize> = (0..=20).map(|it| count(it as f32 / 20.0)).collect();
        assert!(steps.windows(2).all(|it| it[0] <= it[1]) && steps[20] > steps[0] + 800, "{steps:?}");
        // The ink is never wider than the paper, and lies right on top of it.
        let mesh = form(1.0);
        let ink = mesh.corners.iter().filter(|it| it.tint[..3] == INK.colour);
        for corner in ink {
            let [x, y, z] = corner.position;
            assert!(x > -0.035 && x < 0.095 && (0.0045..0.0047).contains(&y), "{x} {y}");
            assert!((-0.062..-0.030).contains(&z), "{z}");
        }
    }

    #[test]
    fn the_tip_of_the_pen_follows_the_line() {
        let mut last = form_pen(0.0);
        for step in 1..=400 {
            let here = form_pen(step as f32 / 400.0);
            assert!(here.distance(last) < 0.005, "{here} after {last}");
            last = here;
        }
        assert!(last.x > 0.02);
    }

    #[test]
    fn a_ticket_folds_in_its_middle() {
        let size = |folded: f32| {
            let (low, high) = ticket(folded).bounds();
            high - low
        };
        let (open, half, shut) = (size(0.0), size(90.0), size(180.0));
        assert!((open.x - 0.150).abs() < 0.002 && (open.y - 0.062).abs() < 0.001 && open.z < 0.003, "{open}");
        assert!((half.x - 0.075).abs() < 0.004 && (half.z - 0.075).abs() < 0.004, "{half}");
        assert!((shut.x - 0.075).abs() < 0.002 && shut.z < 0.006, "{shut}");
        // However far it is folded, its print is on the side that faces away from its back.
        for folded in [0.0, 60.0, 120.0] {
            let mesh = ticket(folded);
            let side = |colour: [u8; 3]| mesh.corners.iter().filter(move |it| it.tint[..3] == colour);
            for front in side([236, 212, 140]) {
                let at = Vec3::from(front.position);
                let behind = side([226, 206, 150]).map(|it| Vec3::from(it.position) - at).min_by(|a, b| a.length().total_cmp(&b.length()));
                let [x, y, z, _] = front.normal.map(f32::from);
                assert!(behind.is_some_and(|it| it.dot(vec3(x, y, z)) < 0.0), "folded by {folded} at {at}");
            }
        }
        // All of its print is on the paper, and one can read what it costs.
        let print = |mesh: &Mesh| mesh.corners.iter().filter(|it| it.tint[..3] == PRINT.colour).count();
        assert!(print(&ticket(0.0)) > 300);
    }

    #[test]
    fn every_card_has_another_name() {
        let all: Vec<Mesh> = (0..CARDS).map(name_card).collect();
        for (index, mesh) in all.iter().enumerate() {
            let (low, high) = mesh.bounds();
            assert!((high - low).distance(vec3(0.40, 0.28, 0.0036)) < 0.002, "{index}: {low} {high}");
            assert!(all[..index].iter().all(|other| other.corners != mesh.corners));
        }
    }
}
