//! How a bike race stands, in the lower right corner: the place that he has, the time and the lap, and below that
//! everybody with how far they are behind whoever leads. Before that, in the middle of the picture, it counts down.

use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, pos2, vec2};
use studio_play::racing::{Line, Table};

use crate::ui::bold;

/// How wide it is, how high the part with his place is and a line of the others, and how far the parts are apart, in the
/// units of the cards.
const WIDE: f32 = 236.0;
const HIGH: f32 = 62.0;
const LINE: f32 = 27.0;
const APART: f32 = 5.0;
const EDGE: f32 = 13.0;
/// How large his place is, the time, a name and everything else.
const NUMBER: f32 = 38.0;
const TIME: f32 = 21.0;
const NAME: f32 = 16.0;
const SMALL: f32 = 13.5;
const DARK: Color32 = Color32::from_rgba_unmultiplied_const(14, 14, 17, 200);
const HIS: Color32 = Color32::from_rgba_unmultiplied_const(238, 176, 30, 62);
const AMBER: Color32 = Color32::from_rgb(255, 184, 56);
const WHITE: Color32 = Color32::from_rgb(250, 248, 242);
const GREY: Color32 = Color32::from_rgb(178, 180, 184);
/// Seconds in which it comes and goes, and for which one still sees that they may go.
const COMES: f32 = 0.20;
const GOES: f32 = 1.0;

#[derive(Default)]
pub struct Card {
    /// What it showed last, and how much of it one sees.
    table: Table,
    share: f32,
}

/// Minutes, seconds and tenths of them.
fn clock(seconds: f32) -> String {
    let tenths = (10.0 * seconds.max(0.0)) as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// A place as one says it, in two parts.
fn ranked(place: usize) -> (usize, &'static str) {
    (place, match place {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    })
}

impl Card {
    /// Draws it with its lower right corner there, and in the middle of the window how it counts down. Without a race it
    /// goes.
    pub fn draw(&mut self, painter: &Painter, (whole, corner): (Rect, Pos2), unit: f32, now: Option<Table>, seconds: f32) {
        self.share = (self.share + if now.is_some() { seconds } else { -seconds } / COMES).clamp(0.0, 1.0);
        if let Some(now) = now {
            self.table = now;
            counts(painter, whole, self.table.since);
        }
        if self.share <= 0.0 {
            return;
        }
        let mut fades = painter.clone();
        fades.multiply_opacity(self.share);
        let (left, right) = (corner.x - WIDE * unit, corner.x);
        let rows = LINE * self.table.lines.len() as f32 * unit;
        let list = Rect::from_min_max(pos2(left, corner.y - rows), pos2(right, corner.y));
        fades.rect_filled(list, 0.0, DARK);
        for (index, line) in self.table.lines.iter().enumerate() {
            let row = Rect::from_min_size(list.min + vec2(0.0, LINE * index as f32 * unit), vec2(list.width(), LINE * unit));
            rider(&fades, row, unit, index + 1, line);
        }
        let head = Rect::from_min_max(pos2(left, list.top() - (APART + HIGH) * unit), pos2(right, list.top() - APART * unit));
        self.head(&fades, head, unit);
    }

    /// His place, and beside it the time, and which lap that is.
    fn head(&self, painter: &Painter, rect: Rect, unit: f32) {
        let Table { name, since, lap, place, lines, best, over } = &self.table;
        painter.rect_filled(rect, 0.0, DARK);
        let (from, to, y) = (rect.left() + EDGE * unit, rect.right() - EDGE * unit, rect.center().y);
        let (number, ends) = ranked(*place);
        let ink = if *over && *place == 1 { AMBER } else { WHITE };
        let low = y + 0.40 * NUMBER * unit;
        let own = painter.text(pos2(from, y), Align2::LEFT_CENTER, number, bold(NUMBER * unit), ink);
        let next = own.right() + 2.0 * unit;
        painter.text(pos2(next, low), Align2::LEFT_BOTTOM, format!("{ends} of {}", lines.len()), FontId::proportional(SMALL * unit), GREY);
        painter.text(pos2(to, y - 11.0 * unit), Align2::RIGHT_CENTER, clock(*since), bold(TIME * unit), WHITE);
        // Where it goes around more than once that counts more than how fast he has been there.
        let below = match best {
            _ if lap[1] > 1 && !over => format!("Lap {} of {}", lap[0], lap[1]),
            Some(best) => format!("Best {}", clock(*best)),
            None => (*name).to_owned(),
        };
        painter.text(pos2(to, y + 12.0 * unit), Align2::RIGHT_CENTER, below, FontId::proportional(SMALL * unit), GREY);
    }
}

/// One of them: the place, the colour of the bike, the name, and how far they are behind.
fn rider(painter: &Painter, row: Rect, unit: f32, place: usize, line: &Line) {
    if line.his {
        painter.rect_filled(row, 0.0, HIS);
    }
    let (from, to, y) = (row.left() + EDGE * unit, row.right() - EDGE * unit, row.center().y);
    let ink = if line.his { WHITE } else { GREY };
    let [r, g, b] = line.colour;
    painter.text(pos2(from, y), Align2::LEFT_CENTER, place, bold(NAME * unit), ink);
    painter.circle_filled(pos2(from + 25.0 * unit, y), 4.6 * unit, Color32::from_rgb(r, g, b));
    painter.text(pos2(from + 38.0 * unit, y), Align2::LEFT_CENTER, line.name, bold(NAME * unit), ink);
    let words = match (line.time, line.gap) {
        _ if line.out => "Out".to_owned(),
        (_, Some(gap)) => format!("+{gap:.1}"),
        (Some(time), None) => clock(time),
        (None, None) => String::new(),
    };
    painter.text(pos2(to, y), Align2::RIGHT_CENTER, words, bold(NAME * unit), ink);
}

/// Three, two, one, and they may go, `since` so many seconds. It stands above the bikes, where there is only the road.
fn counts(painter: &Painter, whole: Rect, since: f32) {
    let (word, share, ink) = if (-3.0..0.0).contains(&since) {
        (format!("{:.0}", (-since).ceil()), since - since.floor(), WHITE)
    } else if (0.0..GOES).contains(&since) {
        ("GO".to_owned(), since / GOES, AMBER)
    } else {
        return;
    };
    let mut fades = painter.clone();
    fades.multiply_opacity((share / 0.07).min(1.0) * ((1.0 - share) / 0.30).min(1.0));
    let (size, at) = (0.16 * whole.height(), pos2(whole.center().x, whole.top() + 0.27 * whole.height()));
    for shadow in [vec2(0.012, 0.018), vec2(-0.008, 0.010)] {
        fades.text(at + shadow * size, Align2::CENTER_CENTER, &word, bold(size), Color32::from_black_alpha(120));
    }
    fades.text(at, Align2::CENTER_CENTER, &word, bold(size), ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_down_shows_everybody_and_stays_inside_the_window() {
        let ctx = egui::Context::default();
        crate::ui::set_style(&ctx);
        let line = |name, his, gap, out| Line { name, colour: [200, 40, 40], his, gap, time: None, out };
        let lines = vec![line("Galang", false, None, false), line("You", true, Some(3.4), false), line("Satria", false, None, true)];
        let table = Table { name: "Nusa Tiga", since: -2.4, lap: [1, 2], lines, place: 2, best: Some(118.4), over: false };
        let mut card = Card::default();
        for (high, now) in [(720.0, Some(table.clone())), (1400.0, Some(Table { since: 0.4, over: true, place: 1, ..table })), (720.0, None)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(1.6 * high, high));
            let input = egui::RawInput { screen_rect: Some(screen), ..Default::default() };
            let mut output = ctx.run_ui(input, |ui| {
                let corner = screen.right_bottom() - vec2(20.0, 20.0);
                card.draw(ui.painter(), (screen, corner), super::super::banner::unit(high), now.clone(), 0.12);
            });
            output.textures_delta.clear();
            let drawn = output.shapes.iter().map(|it| it.shape.visual_bounding_rect()).filter(|it| it.is_positive());
            let all = drawn.fold(Rect::NOTHING, |all, it| all.union(it));
            assert!(!all.is_positive() || screen.contains_rect(all), "{all:?} in {screen:?}");
        }
        assert_eq!(clock(113.27), "1:53.2");
        assert_eq!(ranked(4), (4, "th"));
    }
}
