//! What a wave is worth that he surfs, in the lower right corner: a large number that grows while he rides, with a word
//! for it once it is over, above that each of his moves as he does it, and below it how a heat stands.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, pos2, vec2};
use studio_play::surfing::{Line, Shown, Table};

use crate::ui::bold;

/// How wide it is, how high the part with the number is, a line of the heat and the one above those, and how far the
/// parts are apart, in the units of the cards.
const WIDE: f32 = 236.0;
const HIGH: f32 = 66.0;
const LINE: f32 = 27.0;
const HEAD: f32 = 30.0;
const APART: f32 = 5.0;
const EDGE: f32 = 13.0;
/// How large the number is, a word beside it, a name, and a move.
const NUMBER: f32 = 42.0;
const WORD: f32 = 17.0;
const SMALL: f32 = 13.5;
const NAME: f32 = 16.0;
const MOVE: f32 = 19.0;
const DARK: Color32 = Color32::from_rgba_unmultiplied_const(14, 14, 17, 200);
const HIS: Color32 = Color32::from_rgba_unmultiplied_const(0, 188, 212, 70);
const SEA: Color32 = Color32::from_rgb(92, 224, 238);
const WHITE: Color32 = Color32::from_rgb(250, 248, 242);
const GREY: Color32 = Color32::from_rgb(178, 180, 184);
/// Seconds in which it comes and goes, and in which the number gets to where it should be.
const COMES: f32 = 0.20;
const COUNTS: f32 = 0.16;

#[derive(Default)]
pub struct Scores {
    /// What it showed last, and how much of it one sees.
    table: Table,
    share: f32,
    /// The number as it is shown, which runs after the real one.
    number: f32,
}

/// Minutes and seconds.
fn clock(seconds: f32) -> String {
    let seconds = seconds.ceil().max(0.0) as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl Scores {
    /// Draws it with its lower right corner there. Without anything to show it goes.
    pub fn draw(&mut self, painter: &Painter, corner: Pos2, unit: f32, now: Option<Table>, seconds: f32) {
        self.share = (self.share + if now.is_some() { seconds } else { -seconds } / COMES).clamp(0.0, 1.0);
        if let Some(now) = now {
            self.table = now;
        }
        if self.share <= 0.0 {
            self.number = 0.0;
            return;
        }
        let Table { ride, moves, last, heat, best, place } = &self.table;
        let mut fades = painter.clone();
        fades.multiply_opacity(self.share);
        let mut bottom = corner.y;
        let wide = WIDE * unit;
        let mut part = |high: f32| {
            let rect = Rect::from_min_max(pos2(corner.x - wide, bottom - high * unit), pos2(corner.x, bottom));
            bottom = rect.top() - APART * unit;
            rect
        };
        if let Some((left, lines)) = heat {
            let rect = part(HEAD + LINE * lines.len() as f32 + 5.0);
            fades.rect_filled(rect, 0.0, DARK);
            heat_table(&fades, rect, unit, (*place, *left), lines);
        }
        let word = match (ride, last) {
            (Some(score), _) => Some((*score, "This wave", 1.0)),
            (None, Some((score, word, share))) => Some((*score, *word, *share)),
            _ => None,
        };
        let Some((score, word, share)) = word else {
            self.number = 0.0;
            return;
        };
        self.number += (score - self.number) * (1.0 - (-seconds / COUNTS).exp());
        // The first wave of all has nothing to be compared with.
        let below = if *best > 0.0 { format!("Best at {place} {best:.1}") } else { place.to_string() };
        let mut own = fades.clone();
        own.multiply_opacity(share);
        let rect = part(HIGH);
        own.rect_filled(rect, 0.0, DARK);
        let (left, middle) = (rect.left() + EDGE * unit, rect.center().y);
        let ink = if ride.is_some() { WHITE } else { SEA };
        own.text(pos2(rect.right() - EDGE * unit, middle), Align2::RIGHT_CENTER, format!("{:.1}", self.number), bold(NUMBER * unit), ink);
        own.text(pos2(left, middle - 11.0 * unit), Align2::LEFT_CENTER, word, bold(WORD * unit), WHITE);
        own.text(pos2(left, middle + 11.0 * unit), Align2::LEFT_CENTER, below, FontId::proportional(SMALL * unit), GREY);
        // The newest move is the closest one to the number.
        let mut at = pos2(corner.x, rect.top() - 7.0 * unit);
        for Shown { words, points, share } in moves.iter().rev() {
            let mut own = fades.clone();
            own.multiply_opacity(*share);
            let points = own.layout_no_wrap(format!("+{points:.1}"), bold(MOVE * unit), SEA);
            let words = own.layout_no_wrap(words.clone(), bold(MOVE * unit), WHITE);
            let size = vec2(points.size().x + words.size().x + 9.0 * unit, points.size().y);
            let from = at - size;
            for (galley, x) in [(words.clone(), 0.0), (points.clone(), words.size().x + 9.0 * unit)] {
                let to = from + vec2(x, 0.0);
                for shadow in [vec2(1.2, 1.4), vec2(-0.6, 0.8)] {
                    own.galley_with_override_text_color(to + shadow * unit, galley.clone(), Color32::from_black_alpha(150));
                }
                own.galley(to, galley, WHITE);
            }
            at.y -= size.y + 1.0 * unit;
        }
    }
}

/// Who is where in a heat, and how long it still goes on.
fn heat_table(painter: &Painter, rect: Rect, unit: f32, (place, left): (&str, f32), lines: &[Line]) {
    let (from, to) = (rect.left() + EDGE * unit, rect.right() - EDGE * unit);
    let y = rect.top() + 0.5 * HEAD * unit;
    painter.text(pos2(from, y), Align2::LEFT_CENTER, format!("Heat at {place}"), FontId::proportional(SMALL * unit), GREY);
    // The last half minute is told from the rest.
    let ink = if left < 30.0 { SEA } else { WHITE };
    let time = if left > 0.0 { clock(left) } else { "Last wave".into() };
    painter.text(pos2(to, y), Align2::RIGHT_CENTER, time, bold(NAME * unit), ink);
    for (index, line) in lines.iter().enumerate() {
        let top = rect.top() + (HEAD + LINE * index as f32) * unit;
        let row = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LINE * unit));
        if line.his {
            painter.rect_filled(row, 0.0, HIS);
        }
        let ink = if line.his { WHITE } else { GREY };
        let y = row.center().y;
        painter.text(pos2(from, y), Align2::LEFT_CENTER, index + 1, bold(NAME * unit), ink);
        painter.text(pos2(from + 22.0 * unit, y), Align2::LEFT_CENTER, line.name, bold(NAME * unit), ink);
        painter.text(pos2(to, y), Align2::RIGHT_CENTER, format!("{:.1}", line.score), bold(NAME * unit), ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_shows_the_wave_his_moves_and_the_heat_and_stays_inside_the_window() {
        let ctx = egui::Context::default();
        crate::ui::set_style(&ctx);
        let line = |name, score, his| Line { name, score, his };
        let table = Table {
            ride: Some(6.4),
            moves: vec![Shown { words: "Cutback".into(), points: 0.8, share: 1.0 }, Shown { words: "Tube 2.4 s".into(), points: 2.1, share: 0.6 }],
            last: None,
            heat: Some((213.0, vec![line("Koa", 9.8, false), line("You", 8.1, true), line("Finn", 5.0, false), line("Sura", 0.0, false)])),
            best: 7.2,
            place: "Ulukarang",
        };
        let mut scores = Scores::default();
        for (high, now) in [(720.0, Some(table.clone())), (720.0, Some(Table { ride: None, last: Some((7.0, "Very good", 0.5)), ..table })), (1400.0, None)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(1.6 * high, high));
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                let unit = super::super::banner::unit(high);
                scores.draw(ui.painter(), screen.right_bottom() - vec2(20.0, 20.0), unit, now.clone(), 0.12);
            });
            output.textures_delta.clear();
            let drawn = output.shapes.iter().map(|it| it.shape.visual_bounding_rect()).filter(|it| it.is_positive());
            let all = drawn.fold(Rect::NOTHING, |all, it| all.union(it));
            assert!(!all.is_positive() || screen.contains_rect(all), "{all:?} in {screen:?}");
        }
        assert_eq!(clock(213.2), "3:34");
        assert_eq!(clock(59.0), "0:59");
    }
}
