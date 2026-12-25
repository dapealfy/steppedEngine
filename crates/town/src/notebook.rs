//! Ibu Komang's notebook, a school one in brown paper, open where everybody stands who has ever
//! rented the room behind her kitchen. What Rafael is called from now on is written while one
//! watches.

use std::sync::LazyLock;

use glam::{Vec2, Vec3, vec2, vec3};

use crate::handwriting::{INK, Writing, hers};
use crate::mesh::{Kit, Mesh, Paint, look};
use crate::papers::loose;

/// How wide and how high each of its pages is.
const PAGE: Vec2 = vec2(0.148, 0.200);
/// The first line is so far below the upper edge, and each other one so far below the last.
const TOP: f32 = 0.022;
const PITCH: f32 = 0.0094;
/// Print and ink lie so far above the paper.
const PRINTED: f32 = 0.0002;
const WRITTEN: f32 = 0.0004;
/// How high a small letter is.
const SMALL: f32 = 0.0056;
/// On which line of the right page his name stands, and how far from the fold it begins.
const HIS_LINE: usize = 11;
const HIS_START: f32 = 0.024;

const PAPER: Paint = Paint::new(look::PAINT, [234, 230, 216]).with([10, 0, 0]).aged(0.0);
const BROWN: Paint = Paint::new(look::PAINT, [150, 110, 70]).with([26, 0, 0]).aged(0.15);

/// What stands on the right page above him, on which line, and which names she has crossed out.
const LODGERS: [(usize, &str, &str); 4] =
    [(2, "Kamar", " belakang"), (5, "Agus", " - pulang"), (7, "Rizal", " - kawin"), (9, "Made", " - polisi")];
/// What she has bought, and for how many thousands.
const BOUGHT: [(&str, &str); 6] = [("beras 5 kg", "60"), ("telur 1 rak", "52"), ("minyak 2 l", "45"), ("gula 2 kg", "34"), ("kopi", "18"), ("", "209")];

/// The open notebook, lying on a table: its upper edge points to -z, the middle of its back lies
/// on the origin, and one reads it from +z. "Rafael Saja" appears stroke by stroke as `written`
/// goes from 0 to 1.
pub fn notebook(written: f32) -> Mesh {
    static OTHERS: LazyLock<Mesh> = LazyLock::new(|| {
        let mut mesh = Mesh::default();
        let mut kit = loose(&mut mesh);
        book(&mut kit);
        lines(&mut kit);
        entries(&mut kit);
        mesh
    });
    let mut mesh = OTHERS.clone();
    HIS.draw(&mut loose(&mut mesh), written, &|it| his(it));
    mesh
}

/// Where the tip of the pen is on that page, a little above the paper between two strokes.
pub fn notebook_pen(written: f32) -> Vec3 {
    let (at, up) = HIS.tip(written);
    let it = his(at);
    vec3(it.x, it.y + 0.0001 + up, -it.z)
}

static HIS: LazyLock<Writing> = LazyLock::new(|| hers("Rafael Saja").0);

fn his(at: Vec2) -> Vec3 {
    on(HIS_START + at.x * SMALL, TOP + PITCH * HIS_LINE as f32 - at.y * SMALL, WRITTEN)
}

/// How high the paper is so far from the fold: the pages come out of it steeply, and then lie
/// down on one another.
fn high(aside: f32) -> f32 {
    let far = aside.abs();
    0.0014 + 0.0052 * (1.0 - (-far / 0.0065).exp()) * (-far / 0.075).exp() + 0.0006 * (1.0 - (-far / 0.03).exp())
}

/// From a place to the right of the fold and below the upper edge to the axes of the kit.
fn on(aside: f32, down: f32, lift: f32) -> Vec3 {
    vec3(aside, high(aside) + lift, 0.5 * PAGE.y - down)
}

fn book(kit: &mut Kit<'_>) {
    let cover = PAGE + vec2(0.0018, 0.0036);
    kit.block_shaded(vec3(-cover.x, 0.0, -0.5 * cover.y), vec3(cover.x, 0.0008, 0.5 * cover.y), BROWN, [0.9, 0.95], true);
    // The label on its front, which is the left half of its back while it is open.
    let label = |x: f32, y: f32| vec3(-0.075 + x, -0.0003, y);
    kit.face([label(-0.036, 0.028), label(0.036, 0.028), label(0.036, 0.066), label(-0.036, 0.066)], Vec3::NEG_Y, 0.9, PAPER);
    let edges = Paint { colour: [206, 199, 180], ..PAPER };
    for side in [-1.0_f32, 1.0] {
        let at = |u: f32, v: f32| {
            // More of it close to the fold, where it bends.
            let aside = side * PAGE.x * u * u;
            on(aside, PAGE.y * v, 0.0)
        };
        kit.surface([12, 1], PAGE, &at, &|_| Vec3::Y, 1.0, PAPER);
        for edge in [-0.5, 0.5] {
            let at = |u: f32, v: f32| {
                let aside = side * PAGE.x * u * u;
                vec3(aside, 0.0008 + (high(aside) - 0.0008) * v, edge * PAGE.y)
            };
            kit.surface([12, 1], vec2(PAGE.x, 0.005), &at, &|_| Vec3::Z * edge, 0.8, edges);
        }
        let corner = |up: f32, z: f32| vec3(side * PAGE.x, up, z * PAGE.y);
        let top = high(PAGE.x);
        kit.face([corner(0.0008, -0.5), corner(0.0008, 0.5), corner(top, 0.5), corner(top, -0.5)], Vec3::X * side, 0.8, edges);
    }
    // Two staples hold it together.
    let steel = Paint::new(look::PAINT, [150, 152, 154]).with([210, 0, 0]).aged(0.1);
    for z in [-0.052, 0.052] {
        kit.tube(&[vec3(0.0, 0.0018, z - 0.006), vec3(0.0, 0.0018, z + 0.006)], &[0.0004], 5, steel);
    }
}

/// What is printed on both pages: the lines, and a red one at the margin.
fn lines(kit: &mut Kit<'_>) {
    let blue = Paint { colour: [150, 176, 210], ..PAPER };
    let red = Paint { colour: [206, 120, 116], ..PAPER };
    let count = ((PAGE.y - TOP - 0.004) / PITCH) as usize;
    for side in [-1.0_f32, 1.0] {
        for line in 0..=count {
            let down = TOP + PITCH * line as f32;
            let at = |u: f32, v: f32| on(side * PAGE.x * (0.02 + 0.98 * u * u), down + 0.0003 * v, PRINTED);
            kit.surface([9, 1], vec2(PAGE.x, 0.0003), &at, &|_| Vec3::Y, 1.0, blue);
        }
        let aside = if side > 0.0 { 0.018 } else { 0.018 - PAGE.x };
        let corner = |x: f32, y: f32| on(aside + x, y, PRINTED + 0.00005);
        kit.face([corner(0.0, 0.0), corner(0.0004, 0.0), corner(0.0004, PAGE.y), corner(0.0, PAGE.y)], Vec3::Y, 1.0, red);
    }
}

fn entries(kit: &mut Kit<'_>) {
    let base = |line: usize| TOP + PITCH * line as f32;
    for (line, name, rest) in LODGERS {
        let (writing, _) = hers(&format!("{name}{rest}"));
        writing.draw(kit, 1.0, &|it| on(HIS_START + it.x * SMALL, base(line) - it.y * SMALL, WRITTEN));
        // Their names are crossed out, and what the page is about is underlined.
        let (long, up) = if line > 2 { (hers(name).1, 0.62) } else { (hers(&format!("{name}{rest}")).1, -0.55) };
        let row = |x: f32| on(HIS_START + x * SMALL, base(line) - (up + 0.10 * (1.3 * x).sin() + 0.02 * x) * SMALL, WRITTEN + 0.0001);
        let at = |u: f32, v: f32| row(-0.3 + (long + 0.4) * u) + Vec3::Z * 0.0006 * v;
        kit.surface([10, 1], vec2(0.05, 0.0006), &at, &|_| Vec3::Y, 1.0, INK);
    }
    for (index, (what, much)) in BOUGHT.into_iter().enumerate() {
        let down = base(2 + 2 * index);
        hers(what).0.draw(kit, 1.0, &|it| on(0.024 - PAGE.x + it.x * SMALL, down - it.y * SMALL, WRITTEN));
        let (number, long) = hers(much);
        number.draw(kit, 1.0, &|it| on(-0.014 + (it.x - long) * SMALL, down - it.y * SMALL, WRITTEN));
    }
    // The line above what it comes to.
    let down = base(11) - 0.0045;
    let corner = |x: f32, y: f32| on(x, down + y, WRITTEN);
    kit.face([corner(-0.036, 0.0), corner(-0.010, -0.0006), corner(-0.010, 0.0), corner(-0.036, 0.0006)], Vec3::Y, 1.0, INK);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn his_name_appears_on_its_own_line() {
        let steps: Vec<usize> = (0..=20).map(|it| notebook(it as f32 / 20.0).triangles()).collect();
        assert!(steps.windows(2).all(|it| it[0] <= it[1]) && steps[20] > steps[0] + 800, "{steps:?}");
        let before = notebook(0.0).corners.len();
        for corner in &notebook(1.0).corners[before..] {
            let [x, y, z] = corner.position;
            assert!((0.022..0.092).contains(&x) && y > 0.0014 && y < 0.008, "{x} {y}");
            // The line that he stands on, seen from the middle of the page.
            let line = TOP + PITCH * HIS_LINE as f32 - 0.5 * PAGE.y;
            assert!((line - 0.014..line + 0.007).contains(&z), "{z} on {line}");
        }
    }

    #[test]
    fn the_pen_is_where_the_ink_ends() {
        let mut last = notebook_pen(0.0);
        for step in 1..=600 {
            let here = notebook_pen(step as f32 / 600.0);
            assert!(here.distance(last) < 0.004, "{here} after {last}");
            last = here;
        }
        assert!(last.x > 0.07);
    }
}
