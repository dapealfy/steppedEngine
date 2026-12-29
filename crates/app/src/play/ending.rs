//! The words on the screen once it is over with him. They come with a blow, large and worn: "You died" as red as blood
//! with a cut through all of it, and "Arrested" as a stencil over which the lights of the police flash. Then everything
//! around them gets black, and for a moment one sees the world only through them, before they fill up again and a small
//! line says what it has cost him. Black bars above and below make a film of it all.
//!
//! `scripts/endings/words.py` has drawn both of them.

use egui::epaint::Vertex;
use egui::epaint::text::{LayoutJob, TextFormat};
use egui::{Color32, ColorImage, Context, Mesh, Painter, Rect, Rgba, Shape, TextureHandle, TextureId, TextureOptions, pos2, vec2};
use studio_assets::Image;
use studio_play::purse::written;
use studio_play::{End, Over};

use crate::ui::bold;

/// White is where a letter is.
const WORDS: [&[u8]; 2] = [include_bytes!("../../../../assets/endings/died.png"), include_bytes!("../../../../assets/endings/arrested.png")];
/// How wide they are, as a share of the picture, and at most for how high that is.
const WIDE: [f32; 2] = [0.80, 0.86];
const WIDEST: f32 = 1.75;
/// The picture between the bars is so many times as wide as it is high, and they come within so many seconds.
const FILM: f32 = 2.39;
const COMES: f32 = 0.45;
/// Seconds in which a word comes down onto the picture, how much larger it is before that, and for how long it shakes.
const FALLS: f32 = 0.15;
const LARGER: f32 = 0.60;
const SHAKES: f32 = 0.32;
/// Meanwhile and after that it slowly gets larger, by so much, within about so many seconds.
const GROWS: (f32, f32) = (0.10, 7.0);
/// How far it has to be on its way into the dark until everything around the words is black, and how much of their own
/// colour is left in them then.
const BLACK: f32 = 0.42;
const GLASS: [f32; 2] = [0.0, 0.42];
/// Blood, at the upper and at the lower edge of the letters.
const BLOOD: [[f32; 3]; 2] = [[222.0, 24.0, 18.0], [112.0, 5.0, 8.0]];
/// The stencil, and both lights of the police.
const PAINT: [f32; 3] = [206.0, 212.0, 226.0];
const RED: [f32; 3] = [255.0, 34.0, 44.0];
const BLUE: [f32; 3] = [40.0, 96.0, 255.0];
/// How often each of the lights comes on in a second, and how far they shine into the picture, and how strongly.
const FLASHES: f32 = 1.15;
const SHINES: (f32, f32) = (0.46, 0.20);
/// Into so many pieces a word is cut for its colours.
const PIECES: usize = 28;

/// Both words, once they have been needed: their letters, and the black around them.
#[derive(Default)]
pub struct Words([Option<[TextureHandle; 2]>; 2]);

fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let t = ((at - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mixed(one: [f32; 3], other: [f32; 3], share: f32) -> [f32; 3] {
    [0, 1, 2].map(|it| one[it] + (other[it] - one[it]) * share.clamp(0.0, 1.0))
}

/// That colour, and so much of what is behind it left out.
fn ink([r, g, b]: [f32; 3], solid: f32) -> Color32 {
    let it = Color32::from_rgb(r as u8, g as u8, b as u8);
    Color32::from(Rgba::from(it) * solid.clamp(0.0, 1.0))
}

/// How bright the red light on their left and the blue one on their right are so many seconds later, from 0 to 1: one
/// flashes twice, and then the other one does.
fn lights(since: f32) -> [f32; 2] {
    [0.0, 0.5].map(|late| {
        let at = (since * FLASHES + late).fract();
        if at < 0.44 { (-(at % 0.22) / 0.075).exp() } else { 0.0 }
    })
}

/// How the stencil looks in that light, from its left end at 0 to its right one at 1.
fn lit(across: f32, since: f32) -> [f32; 3] {
    let [red, blue] = lights(since);
    let (left, right) = (1.0 - smooth(0.05, 0.80, across), smooth(0.20, 0.95, across));
    mixed(mixed(PAINT, RED, left * (0.42 + 0.58 * red)), BLUE, right * (0.42 + 0.58 * blue))
}

impl Words {
    fn of(&mut self, ctx: &Context, how: End) -> [TextureId; 2] {
        let handles = self.0[how as usize].get_or_insert_with(|| {
            let image = Image::decode(WORDS[how as usize]).expect("the words of the endings are a part of the program");
            let size = [image.width, image.height].map(|it| it as usize);
            let picture = |name: &str, of: &dyn Fn(u8) -> Color32| {
                let pixels = image.pixels.iter().map(|it| of(it[0])).collect();
                ctx.load_texture(format!("ending {name} {}", how as usize), ColorImage::new(size, pixels), TextureOptions::LINEAR)
            };
            [picture("letters", &|it| Color32::from_white_alpha(it)), picture("around", &|it| Color32::from_black_alpha(255 - it))]
        });
        [handles[0].id(), handles[1].id()]
    }

    /// Draws all of that over the picture.
    pub fn draw(&mut self, painter: &Painter, whole: Rect, over: &Over) {
        let (high, wide) = (whole.height(), whole.width());
        let elsewhere = over.cost.is_some();
        let letters = Rect::from_center_size(whole.center(), {
            let wide = (WIDE[over.how as usize] * wide).min(WIDEST * high);
            vec2(wide, 0.25 * wide)
        });
        if !elsewhere {
            if over.how == End::IsArrested {
                shines(painter, whole, over.since);
            }
            let bar = 0.5 * (high - wide / FILM).max(0.10 * high) * smooth(0.0, COMES, over.since);
            for rect in [Rect::from_min_size(whole.min, vec2(wide, bar)), Rect::from_min_size(whole.left_bottom() - vec2(0.0, bar), vec2(wide, bar))] {
                painter.rect_filled(rect, 0.0, Color32::BLACK);
            }
        }
        // Behind the words, and at the other place in front of everything.
        let field = if elsewhere { over.dark } else { smooth(0.0, BLACK, over.dark) };
        if over.word < 0.0 {
            painter.rect_filled(whole, 0.0, Color32::from_black_alpha((255.0 * field) as u8));
            return;
        }
        let came = 1.0 - (1.0 - (over.word / FALLS).min(1.0)).powi(3);
        let scale = (1.0 + LARGER * (1.0 - came)) * (1.0 + GROWS.0 * (1.0 - (-over.word / GROWS.1).exp()));
        let shaken = 0.010 * high * (-over.word / (0.3 * SHAKES)).exp() * came;
        let at = letters.center() + shaken * vec2((71.0 * over.word).sin(), (93.0 * over.word + 1.0).cos());
        let letters = Rect::from_center_size(at, letters.size() * scale);
        let [filled, around] = self.of(painter.ctx(), over.how);
        // The picture ends at the rim of the letters' own one, whose last pixels go on over all of the rest.
        let share = |it: egui::Pos2| ((it - letters.min) / letters.size()).to_pos2();
        let mut black = Mesh::with_texture(around);
        black.add_rect_with_uv(whole, Rect::from_min_max(share(whole.min), share(whole.max)), Color32::from_white_alpha((255.0 * field) as u8));
        // One sees the world through them for a moment, and then they fill up.
        let glass = GLASS[over.how as usize];
        let solid = if elsewhere { over.dark } else { 0.95 * came * (1.0 - (1.0 - glass) * smooth(0.0, BLACK, over.dark) * (1.0 - smooth(0.62, 0.98, over.dark))) };
        if !elsewhere {
            let below = Rect::from_center_size(letters.center() + vec2(0.0, 0.007 * high), letters.size());
            painter.add(coloured(filled, below, |_, _| Color32::from_black_alpha((120.0 * came * (1.0 - field)) as u8)));
        }
        painter.add(Shape::mesh(black));
        // A blow lights them up.
        let blow = (-over.word / 0.16).exp();
        painter.add(coloured(filled, letters, |across, down| match over.how {
            End::Dies => ink(mixed(mixed(BLOOD[0], BLOOD[1], smooth(0.05, 0.95, down)), [255.0, 170.0, 150.0], 0.8 * blow), solid),
            End::IsArrested => ink(mixed(lit(across, over.word), [255.0; 3], 0.8 * blow), solid),
        }));
        if let Some(cost) = over.cost.filter(|it| *it > 0) {
            let words = match over.how {
                End::Dies => format!("THE CLINIC TOOK {}", written(cost)),
                End::IsArrested => format!("YOU PAID A FINE OF {}", written(cost)),
            };
            let format = TextFormat { font_id: bold(0.026 * high), color: ink([236.0, 234.0, 230.0], over.dark), extra_letter_spacing: 0.0055 * high, ..TextFormat::default() };
            let line = painter.layout_job(LayoutJob::single_section(words, format));
            painter.galley(pos2(letters.center().x - 0.5 * line.size().x, letters.bottom() + 0.030 * high), line, Color32::WHITE);
        }
    }
}

/// A picture of letters in colours that change from its left to its right and from its top to its bottom.
fn coloured(texture: TextureId, rect: Rect, of: impl Fn(f32, f32) -> Color32) -> Shape {
    let mut mesh = Mesh::with_texture(texture);
    for row in 0..=2 {
        for piece in 0..=PIECES {
            let (across, down) = (piece as f32 / PIECES as f32, 0.5 * row as f32);
            mesh.vertices.push(Vertex { pos: rect.lerp_inside(vec2(across, down)), uv: pos2(across, down), color: of(across, down) });
        }
    }
    let wide = PIECES as u32 + 1;
    for corner in (0..2 * wide).filter(|it| (it + 1) % wide != 0) {
        mesh.add_triangle(corner, corner + 1, corner + wide);
        mesh.add_triangle(corner + 1, corner + wide + 1, corner + wide);
    }
    Shape::mesh(mesh)
}

/// The lights of the police shine into the picture from both of its sides.
fn shines(painter: &Painter, whole: Rect, since: f32) {
    let strong = SHINES.1 * smooth(0.0, 1.0, since);
    for (light, colour, from) in [(0, RED, whole.left()), (1, BLUE, whole.right())] {
        let bright = strong * (0.25 + 0.75 * lights(since)[light]);
        let to = from + SHINES.0 * whole.width() * if light == 0 { 1.0 } else { -1.0 };
        let mut mesh = Mesh::default();
        for (x, ink) in [(from, ink(colour, bright)), (to, Color32::TRANSPARENT)] {
            mesh.colored_vertex(pos2(x, whole.top()), ink);
            mesh.colored_vertex(pos2(x, whole.bottom()), ink);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 3, 2);
        painter.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_words_are_there_and_nothing_of_them_touches_their_rim() {
        for word in WORDS {
            let image = Image::decode(word).unwrap();
            assert_eq!(image.width, 4 * image.height);
            let at = |x: u32, y: u32| image.pixels[(y * image.width + x) as usize][0];
            assert!((0..image.width).all(|x| at(x, 0) == 0 && at(x, image.height - 1) == 0));
            assert!((0..image.height).all(|y| at(0, y) == 0 && at(image.width - 1, y) == 0));
            let filled = image.pixels.iter().filter(|it| it[0] > 200).count() as f32 / image.pixels.len() as f32;
            assert!((0.25..0.75).contains(&filled), "{filled} of it is letters");
        }
    }

    #[test]
    fn red_and_blue_take_turns() {
        let bright = |light: usize| (0..200).map(move |it| lights(it as f32 / 200.0 / FLASHES)[light]);
        for light in [0, 1] {
            assert!(bright(light).fold(0.0, f32::max) > 0.95 && bright(light).fold(1.0, f32::min) == 0.0);
        }
        assert!(bright(0).zip(bright(1)).all(|(red, blue)| red == 0.0 || blue == 0.0), "both shine at once");
        let [left, right] = [0.0, 1.0].map(|it| lit(it, 0.0));
        assert!(left[0] > left[2] && right[2] > right[0]);
    }
}
