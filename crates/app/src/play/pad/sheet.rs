//! All that the buttons of a controller do, on one dark sheet in the middle of the screen. It is there while he holds
//! View, or Create on one for the PlayStation, and for a few seconds after he has tapped it.

use egui::{Align2, Color32, FontId, Rect, Ui, pos2, vec2};

use super::Pad;
use crate::play::{banner, hint};
use crate::ui::bold;

/// What the buttons do on his feet, at the wheel, and everywhere. A cap that belongs to two of them stands beside both.
const FOOT: [(&str, &str); 11] = [
    ("[|Left stick]", "Walk"),
    ("[|Right stick]", "Look around"),
    ("[|A]", "Hold to run"),
    ("[|X]", "Jump, climb"),
    ("[|Y]", "Get in, take the helm, rent, sleep"),
    ("[|LT]", "Hold near someone to talk, or to aim"),
    ("[|RT]", "Punch, shoot, throw, cast a rod"),
    ("[|RB]", "Guard"),
    ("[|B]", "Reload, or put away what you hold"),
    ("[|→]", "Fish, sell, try on clothes"),
    ("[|←]", "Shotgun on your back"),
];
const WHEEL: [(&str, &str); 10] = [
    ("[|Left stick]", "Steer"),
    ("[|LS]", "Hold for horn"),
    ("[|RT]", "Gas"),
    ("[|LT]", "Brake, then reverse"),
    ("[|A] [|RB]", "Handbrake"),
    ("[|Y]", "Get out, or jump out"),
    ("[|←]", "Next radio station, or hold it to choose one"),
    ("[|RT] [|LT]", "Up and down in a helicopter"),
    ("[|↓] [Menu]", "Hold and tap to be filmed, [|↓] ends it"),
    ("[|B]", "Hold while filmed: the car drives itself"),
];
const EVERYWHERE: [(&str, &str); 6] = [
    ("[|RS]", "Hold to look from the front"),
    ("[|LB]", "Hold for your things, tap to swap hands"),
    ("[|↑]", "Phone, [|A] chooses and [|B] goes back"),
    ("[|↓]", "Money, or hold it to put the phone away"),
    ("[Menu]", "Map, and there hold [View] to leave Play"),
    ("[View]", "This sheet"),
];

/// How wide the sheet is and how high a line on it, how wide the caps are before the words, and how large those are, in
/// the units of the cards.
const WIDE: f32 = 900.0;
const LINE: f32 = 32.0;
const CAPS: f32 = 74.0;
const SIZE: f32 = 17.0;
const EDGE: f32 = 26.0;
const HEAD: f32 = 36.0;
const DARK: Color32 = Color32::from_rgba_unmultiplied_const(14, 14, 17, 226);
const INK: Color32 = Color32::from_rgb(240, 240, 238);
const GREY: Color32 = Color32::from_rgb(158, 160, 164);
/// Seconds in which it goes.
const GOES: f32 = 0.12;

impl Pad {
    /// Draws the sheet, if he wants to see it.
    pub fn draw(&self, ui: &Ui) {
        if self.reads <= 0.0 {
            return;
        }
        let whole = ui.max_rect();
        let unit = banner::unit(whole.height()).min(whole.width() / (WIDE + 60.0));
        let mut painter = ui.painter().clone();
        painter.multiply_opacity((self.reads / GOES).min(1.0));
        // At the wheel there is less to say, and so what he can do everywhere stands below that.
        let below = (WHEEL.len() as f32 + 1.0) * LINE + 0.5 * HEAD;
        let ends = |lines: usize| HEAD + (lines - 1) as f32 * LINE;
        let high = ends(FOOT.len()).max(below + ends(EVERYWHERE.len())) + 2.0 * EDGE;
        let sheet = Rect::from_center_size(whole.center(), vec2(WIDE, high) * unit);
        painter.rect_filled(whole, 0.0, Color32::from_black_alpha(70));
        painter.rect_filled(sheet, 0.0, DARK);
        let part = |at: egui::Pos2, name: &str, all: &[(&str, &str)]| {
            painter.text(at, Align2::LEFT_CENTER, name, bold(14.0 * unit), GREY);
            for (row, (caps, words)) in all.iter().enumerate() {
                let y = at.y + (HEAD + row as f32 * LINE) * unit;
                let caps = painter.layout_job(hint::keyed(caps, &FontId::proportional(SIZE * unit), INK));
                let words = painter.layout_job(hint::keyed(words, &FontId::proportional(SIZE * unit), INK));
                painter.galley(pos2(at.x, y - 0.5 * caps.size().y), caps, INK);
                painter.galley(pos2(at.x + CAPS * unit, y - 0.5 * words.size().y), words, INK);
            }
        };
        let first = sheet.min + vec2(EDGE, EDGE) * unit;
        part(first, "ON FOOT", &FOOT);
        let second = first + vec2(0.46 * WIDE, 0.0) * unit;
        part(second, "DRIVING", &WHEEL);
        part(second + vec2(0.0, below) * unit, "ANYWHERE", &EVERYWHERE);
    }
}
