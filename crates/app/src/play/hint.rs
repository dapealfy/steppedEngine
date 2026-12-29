//! What Play tells him besides the story, such as how to fish: a dark box at the upper left. There is
//! nothing else in that place, so it moves nobody's words aside. In any text here a key that stands in
//! brackets, as in "Press [E] to fish.", is a white cap with black letters. With a controller in his hands
//! it is the button that does the same, see `pad/caps.rs`.

use std::sync::Arc;

use egui::epaint::text::{LayoutJob, TextFormat};
use egui::{Align, Color32, CornerRadius, FontId, Galley, Margin, Painter, Pos2, Rect, pos2, vec2};

use super::pad::caps;
use super::{banner, minimap};
use crate::ui::bold;

/// How large the letters in the box are, how wide its lines get, and how far they stay from its edges:
/// at the sides, above and below. In the units of the cards.
const SIZE: f32 = 18.5;
const WIDE: f32 = 322.0;
const AROUND: [f32; 3] = [13.0, 5.5, 8.0];
/// How far down the window it begins, as a share of its height.
const BELOW: f32 = 0.25;
const DARK: Color32 = Color32::from_rgba_unmultiplied_const(14, 14, 17, 200);
const INK: Color32 = Color32::from_rgb(240, 240, 238);
/// How thick the line is that shows how long a key has been held.
const HELD: f32 = 2.5;
/// Seconds in which the box comes and goes.
const COMES: f32 = 0.18;
/// What stands on a cap, and how large that is beside the words around it.
const LETTERS: Color32 = Color32::from_rgb(12, 12, 14);
const SMALLER: f32 = 0.80;

/// A text with its keys on caps.
pub fn keyed(words: &str, font: &FontId, colour: Color32) -> LayoutJob {
    let size = font.size;
    let beside = (0.36 * size).round() as i8;
    let plain = TextFormat::simple(font.clone(), colour);
    let cap = TextFormat {
        background: Color32::WHITE,
        expand_bg: 0.0,
        // Capitals stand a little high in their line, so there is more of the cap below them.
        background_margin: Margin { left: beside, right: beside, top: 0, bottom: (0.09 * size).round() as i8 },
        background_corner_radius: CornerRadius::from(0.26 * size),
        valign: Align::Center,
        ..TextFormat::simple(bold(SMALLER * size), LETTERS)
    };
    // Every second part stands in brackets.
    let mut parts: Vec<(bool, &str)> = Vec::new();
    for (index, part) in words.split(['[', ']']).enumerate() {
        let key = index % 2 == 1;
        if key && caps::cap(part).says.is_empty() {
            // The button before it does that too, and so there is no gap for it either.
            parts.pop_if(|it| it.1 == " ");
        } else {
            parts.push((key, part));
        }
    }
    let mut job = LayoutJob::default();
    for (key, part) in parts.into_iter().filter(|it| !it.1.is_empty()) {
        if key {
            let own = caps::cap(part);
            let corner = if own.round { CornerRadius::same(u8::MAX) } else { cap.background_corner_radius };
            job.append(&own.says.replace(' ', "\u{a0}"), 0.0, TextFormat { background_corner_radius: corner, ..cap.clone() });
        } else if let Some(before) = part.strip_suffix(' ') {
            // A key stays in one line with the word before it.
            job.append(&format!("{before}\u{a0}"), 0.0, plain.clone());
        } else {
            job.append(part, 0.0, plain.clone());
        }
    }
    job
}

/// The same text all in black, its caps as well: for the shadow below it.
pub fn shade(painter: &Painter, galley: &Galley) -> Arc<Galley> {
    let mut job = LayoutJob::clone(&galley.job);
    for section in &mut job.sections {
        section.format.color = Color32::BLACK;
        if section.format.background != Color32::TRANSPARENT {
            section.format.background = Color32::BLACK;
        }
    }
    painter.layout_job(job)
}

/// Writes a text with its middle there. Caps count as they are seen, which is wider than their letters.
pub fn centred(painter: &Painter, middle: Pos2, job: LayoutJob) {
    let galley = painter.layout_job(job);
    painter.galley(middle - galley.mesh_bounds.center().to_vec2(), galley, INK);
}

/// The box.
#[derive(Default)]
pub struct Hints {
    /// What it said last, and how far the key for that is held, from 0 to 1.
    words: String,
    held: f32,
    /// How much of it one sees.
    share: f32,
}

impl Hints {
    /// Draws what there is to say now, and how far the key for it is held. Without anything to say
    /// it goes.
    pub fn draw(&mut self, painter: &Painter, whole: Rect, now: Option<(String, f32)>, seconds: f32) {
        self.share = (self.share + if now.is_some() { seconds } else { -seconds } / COMES).clamp(0.0, 1.0);
        if let Some(now) = now {
            (self.words, self.held) = now;
        }
        if self.share <= 0.0 {
            return;
        }
        let unit = banner::unit(whole.height());
        let [beside, above, below] = AROUND.map(|it| it * unit);
        let mut job = keyed(&self.words, &FontId::proportional(SIZE * unit), INK);
        job.wrap.max_width = WIDE * unit;
        let text = painter.layout_job(job);
        // A cap at the end of a line is wider than its letters.
        let size = vec2(text.rect.right().max(text.mesh_bounds.right()), text.rect.height());
        let at = pos2(minimap::corner(whole).left(), whole.top() + BELOW * whole.height());
        let face = Rect::from_min_size(at, size + vec2(2.0 * beside, above + below));
        let mut fades = painter.clone();
        fades.multiply_opacity(self.share);
        fades.rect_filled(face, 0.0, DARK);
        if self.held > 0.0 {
            let line = vec2(self.held.min(1.0) * face.width(), HELD * unit);
            fades.rect_filled(Rect::from_min_size(face.left_bottom() - vec2(0.0, line.y), line), 0.0, Color32::WHITE);
        }
        fades.galley(at + vec2(beside, above), text, INK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_stands_in_brackets_is_a_key() {
        let job = keyed("Hold [Right mouse], or press [E].", &FontId::proportional(18.0), INK);
        assert_eq!(job.text, "Hold\u{a0}Right\u{a0}mouse, or press\u{a0}E.");
        let keys = job.sections.iter().filter(|it| it.format.background == Color32::WHITE).map(|it| &job.text[it.byte_range.start.0..it.byte_range.end.0]);
        assert_eq!(keys.collect::<Vec<_>>(), ["Right\u{a0}mouse", "E"]);
    }

    #[test]
    fn with_a_controller_the_caps_are_its_buttons() {
        caps::tests::with(caps::Hands::PlayStation, || {
            let job = keyed("Hold [Right mouse], or press [Space].", &FontId::proportional(18.0), INK);
            assert_eq!(job.text, "Hold\u{a0}L2, or press\u{a0}\u{e900}.");
            let round: Vec<bool> = job.sections.iter().filter(|it| it.format.background == Color32::WHITE).map(|it| it.format.background_corner_radius.nw == u8::MAX).collect();
            assert_eq!(round, [false, true]);
        });
    }

    #[test]
    fn four_keys_can_be_one_stick() {
        let says = || keyed("Fly with [W|Left stick] [A|] [S|] [D|].", &FontId::proportional(18.0), INK).text;
        assert_eq!(says(), "Fly with\u{a0}W\u{a0}A\u{a0}S\u{a0}D.");
        caps::tests::with(caps::Hands::Xbox, || assert_eq!(says(), "Fly with\u{a0}L\u{e90e}."));
    }

    #[test]
    fn a_button_without_a_letter_has_a_sign_of_its_own() {
        let ctx = egui::Context::default();
        crate::ui::set_style(&ctx);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().fonts_mut(|fonts| {
                for size in [bold(18.0), FontId::proportional(14.0)] {
                    assert!((0xe900..=0xe90e).filter_map(char::from_u32).all(|it| fonts.has_glyph(&size, it)));
                }
            });
        });
        output.textures_delta.clear();
    }
}
