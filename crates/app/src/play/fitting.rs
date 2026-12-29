//! The list from which he chooses clothes, at the left of the window: in a clothes shop all that it sells, and
//! anywhere else what he owns. He stands beside it and has on whatever is chosen, before he pays for it.

use egui::{Align2, Color32, FontId, InputState, Key, Rect, Ui, pos2, vec2};
use studio_assets::people::wardrobe::Sort;
use studio_play::closet::{Line, Rack};
use studio_play::phone::Press;
use studio_play::purse::written;

use super::{banner, begins, hint, minimap};
use crate::ui::{bold, poster};

/// How wide it is, how high the board with the name of the shop, the names of its parts and each of its lines are,
/// and how far its words stay from its edges. The window is 900 of these units high.
const WIDE: f32 = 372.0;
const BOARD: f32 = 84.0;
const PARTS: f32 = 42.0;
const LINE: f32 = 41.0;
const EDGE: f32 = 16.0;
/// How far down the window it begins, as a share of its height.
const BELOW: f32 = 0.12;
/// So many lines are there at once at most: with more of them it goes along with the chosen one.
const MOST: usize = 11;
/// Seconds in which it comes.
const COMES: f32 = 0.22;
/// The board over what he owns.
const SLATE: [u8; 3] = [52, 60, 70];
const WHITE: [u8; 3] = [240, 240, 238];
const DARK: Color32 = Color32::from_rgba_unmultiplied_const(14, 14, 17, 214);
const INK: Color32 = Color32::from_rgb(240, 240, 238);
const GREY: Color32 = Color32::from_rgb(158, 158, 160);
/// What he has not enough money for, on the dark and on the chosen line.
const DEAR: [Color32; 2] = [Color32::from_rgb(255, 138, 122), Color32::from_rgb(176, 42, 28)];

/// What the keys do while it is open: those for walking do the same as the arrows.
pub fn presses(input: &InputState) -> Vec<Press> {
    let all: [(Press, &[Key]); 6] = [
        (Press::Up, &[Key::ArrowUp, Key::W]),
        (Press::Down, &[Key::ArrowDown, Key::S]),
        (Press::Left, &[Key::ArrowLeft, Key::A]),
        (Press::Right, &[Key::ArrowRight, Key::D]),
        (Press::Choose, &[Key::E, Key::Enter, Key::Space]),
        (Press::Back, &[Key::Escape, Key::Backspace, Key::F, Key::C]),
    ];
    all.into_iter().filter(|(_, keys)| keys.iter().any(|it| begins(input, *it))).map(|it| it.0).collect()
}

/// What a part of it is called.
fn name(it: Sort) -> &'static str {
    match it {
        Sort::Tee => "T-Shirts",
        Sort::Shirt => "Shirts",
        Sort::Shorts => "Shorts",
        Sort::Pants => "Pants",
        Sort::Shoes => "Shoes",
    }
}

/// The first of so many lines that is there, so that one sees the chosen one.
fn first(chosen: usize, many: usize) -> usize {
    (chosen + 1 + MOST / 2).clamp(MOST, many.max(MOST)) - MOST
}

/// What stands beside a garment, and its colour on the dark and on the chosen line.
fn beside(line: &Line, rack: &Rack) -> (String, [Color32; 2]) {
    let plain = [GREY, Color32::from_gray(92)];
    if line.worn {
        ("Wearing".into(), plain)
    } else if line.owned {
        (if rack.shop.is_some() { "Owned".into() } else { String::new() }, plain)
    } else {
        (written(line.price), if line.price > rack.rusos { DEAR } else { [INK, Color32::BLACK] })
    }
}

/// Draws it, with what the keys do below it.
pub fn draw(ui: &Ui, rack: &Rack) {
    let (whole, mut painter) = (ui.max_rect(), ui.painter().clone());
    painter.multiply_opacity((rack.since / COMES).clamp(0.0, 1.0));
    let unit = banner::unit(whole.height());
    let corner = pos2(minimap::corner(whole).left(), whole.top() + BELOW * whole.height());
    let strip = |top: f32, high: f32| Rect::from_min_size(corner + vec2(0.0, top) * unit, vec2(WIDE, high) * unit);

    let (title, colours) = rack.shop.map_or(("My clothes", [SLATE, WHITE]), |it| (it.name(), it.colours()));
    let [ground, letters] = colours.map(|[r, g, b]| Color32::from_rgb(r, g, b));
    let board = strip(0.0, BOARD);
    painter.rect_filled(board, 0.0, ground);
    painter.text(board.center(), Align2::CENTER_CENTER, title, poster(47.0 * unit), letters);

    let parts = strip(BOARD, PARTS);
    painter.rect_filled(parts, 0.0, Color32::from_rgb(14, 14, 17));
    for (place, &sort) in rack.sorts.iter().enumerate() {
        let size = vec2(parts.width() / rack.sorts.len() as f32, parts.height());
        let part = Rect::from_min_size(parts.min + vec2(place as f32 * size.x, 0.0), size);
        let here = sort == rack.sort;
        painter.text(part.center(), Align2::CENTER_CENTER, name(sort), bold(16.0 * unit), if here { INK } else { GREY });
        if here {
            painter.rect_filled(Rect::from_min_max(part.left_bottom() - vec2(0.0, 3.0 * unit), part.max), 0.0, INK);
        }
    }

    let mut below = BOARD + PARTS;
    for (place, line) in rack.lines.iter().enumerate().skip(first(rack.chosen.unwrap_or(0), rack.lines.len())).take(MOST) {
        let (row, chosen) = (strip(below, LINE), Some(place) == rack.chosen);
        below += LINE;
        painter.rect_filled(row, 0.0, if chosen { INK } else { DARK });
        let (words, colours) = beside(line, rack);
        let ink = if chosen { Color32::BLACK } else { INK };
        painter.text(row.left_center() + vec2(EDGE * unit, 0.0), Align2::LEFT_CENTER, line.shown, FontId::proportional(18.5 * unit), ink);
        painter.text(row.right_center() - vec2(EDGE * unit, 0.0), Align2::RIGHT_CENTER, words, bold(17.0 * unit), colours[usize::from(chosen)]);
    }

    // What it says to what he has just done, and what the keys do now.
    let chooses = match rack.chosen.and_then(|it| rack.lines.get(it)) {
        Some(it) if rack.shop.is_some() && !it.owned => "[E|A] Buy   ",
        Some(it) if rack.shop.is_some() && !it.worn => "[E|A] Wear   ",
        _ => "",
    };
    let keys = format!("[↑] [↓] Choose   [←] [→] Switch\n{chooses}[Esc] {}   [Mouse] Turn", if rack.shop.is_some() { "Leave" } else { "Done" });
    let mut at = corner + vec2(0.0, below + 6.0) * unit;
    for (words, font, share) in [rack.says.map(|(words, share)| (words, bold(17.5 * unit), share)), Some((keys.as_str(), FontId::proportional(16.0 * unit), 1.0))].into_iter().flatten() {
        let mut job = hint::keyed(words, &font, INK);
        job.wrap.max_width = (WIDE - 2.0 * EDGE) * unit;
        // Room for the caps of two lines.
        job.sections.iter_mut().for_each(|it| it.format.line_height = Some(1.55 * font.size));
        let text = painter.layout_job(job);
        let mut fades = painter.clone();
        fades.multiply_opacity(share);
        let face = Rect::from_min_size(at, vec2(WIDE * unit, text.size().y + 14.0 * unit));
        fades.rect_filled(face, 0.0, DARK);
        fades.galley(at + vec2(EDGE, 7.0) * unit, text, INK);
        at.y = face.bottom() + 6.0 * unit;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_always_sees_the_chosen_line() {
        for many in 0..30 {
            for chosen in 0..many {
                let first = first(chosen, many);
                assert!((first..first + MOST).contains(&chosen) && first + MOST <= many.max(MOST), "{chosen} of {many}: {first}");
            }
        }
    }
}
