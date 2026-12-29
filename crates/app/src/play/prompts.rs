//! What the keys do to whoever he has turned to: a short list in the lower right corner, one
//! line for each, with the word in white and the key on a light cap beside it. What cannot be
//! done right now is grey. Below a thin line it says what kind of person that is, as large as
//! the lines above, beside a cap with a mouse whose right button is held. It is there only while he
//! holds that button on somebody. With a controller all of these are its buttons.

use std::sync::Arc;

use egui::epaint::StrokeKind;
use egui::{Color32, CornerRadius, Galley, Painter, Pos2, Rect, Stroke, pos2, vec2};
use studio_play::crowd::{Does, Prompt};
use studio_play::purse::written;
use studio_play::{Offer, Prompts};

use super::pad::caps::{self, Hands};
use crate::ui::bold;

/// How high a line is, how large its word and its cap are, and how far the two are apart, in
/// the units of the cards.
const LINE: f32 = 31.0;
const WORD: f32 = 17.5;
const CAP: f32 = 21.0;
const APART: f32 = 9.0;
/// How large the letter on a cap is, how round its corners are, and how much wider than its
/// word a cap with a whole word on it is.
const LETTER: f32 = 13.0;
const ROUND: f32 = 3.5;
const BESIDE: f32 = 7.0;
/// The line below them: how far from the lines above and below it, and how thick.
const RULE: f32 = 7.0;
const THICK: f32 = 1.3;
/// The cap of the mouse beside the kind of person, which is larger than those of the keys, and
/// the mouse on it: how wide and how high. On the cap of a key it is so much smaller.
const HELD: f32 = 30.0;
const MOUSE: [f32; 2] = [13.5, 19.0];
const ON_KEY: f32 = 0.78;
/// The bar of the other one in a fight: how wide and how thick, and how far from who it is.
const BAR: [f32; 2] = [118.0, 3.5];
const BETWEEN: f32 = 5.0;
/// Seconds in which it comes and goes.
const COMES: f32 = 0.16;
/// What can be done, what cannot right now, what is on a cap, and a blow that is on its way.
const WHITE: Color32 = Color32::from_rgb(250, 248, 242);
const GREY: Color32 = Color32::from_rgb(150, 150, 150);
const DARK: Color32 = Color32::from_rgb(26, 27, 30);
const WARNS: Color32 = Color32::from_rgb(255, 196, 92);
const THEIRS: Color32 = Color32::from_rgb(245, 100, 90);

/// What stands on a cap: a key, or the left button of the mouse.
#[derive(Clone, Copy, PartialEq)]
enum Cap {
    Key(&'static str),
    Click,
}

/// What an action is called, and the key for it.
fn says(does: Does) -> (&'static str, Cap) {
    match does {
        Does::Says(Prompt::Greet) => ("Greet", Cap::Key("R")),
        Does::Says(Prompt::Respond) => ("Respond", Cap::Key("R")),
        Does::Says(Prompt::Talk) => ("Talk", Cap::Key("R")),
        Does::Says(Prompt::Goodbye) => ("Goodbye", Cap::Key("R")),
        Does::Says(Prompt::Thanks) => ("Say thanks", Cap::Key("R")),
        Does::Says(Prompt::Defuse) => ("Defuse", Cap::Key("R")),
        Does::Antagonize => ("Antagonize", Cap::Key("F|B")),
        Does::Strike => ("Strike", Cap::Click),
        Does::Counter => ("Counter", Cap::Click),
        Does::Guard => ("Guard", Cap::Key("Q")),
        Does::Dodge => ("Dodge", Cap::Key("Space")),
        Does::Lead => ("Ask for work", Cap::Key("E|Y")),
        Does::Buys(_) => ("Buy a rod", Cap::Key("E|Y")),
        Does::Sells(_) => ("Sell the fish", Cap::Key("E|Y")),
        Does::Books(_) => ("Buy a ticket", Cap::Key("E|Y")),
        Does::Browses => ("Weapons and ammo", Cap::Key("E|Y")),
    }
}

/// A fight as the screen shows it: his health, his breath and the health of the other one, which is
/// the only one that stands here, from 0 to 1, and whether a blow is on its way to him.
pub type Fight = ([f32; 3], bool);

#[derive(Default)]
pub struct List {
    /// What it said last, how much of it is there, from 0 to 1, and how wide it was.
    last: Option<(Prompts, Option<Fight>)>,
    share: f32,
    wide: f32,
}

/// Letters that one can read on anything: with a soft shadow below them.
fn write(painter: &Painter, at: Pos2, galley: Arc<Galley>, colour: Color32, unit: f32) {
    for (by, dark) in [(vec2(0.0, 1.0), 120), (vec2(0.0, 2.0), 70), (vec2(1.0, 1.0), 60), (vec2(-1.0, 1.0), 60), (vec2(0.0, 3.2), 34)] {
        painter.galley_with_override_text_color(at + by * unit, galley.clone(), Color32::from_black_alpha(dark));
    }
    painter.galley_with_override_text_color(at, galley, colour);
}

/// A mouse around a middle, in one colour, with its left or its right button held, which is
/// of the other colour.
fn mouse(painter: &Painter, middle: Pos2, left: bool, [body, held]: [Color32; 2], unit: f32) {
    let whole = Rect::from_center_size(middle, vec2(MOUSE[0], MOUSE[1]) * unit);
    let round = (0.5 * MOUSE[0] * unit) as u8;
    let line = Stroke::new(1.3 * unit, held);
    painter.rect_filled(whole, CornerRadius::same(round), body);
    // Its buttons are the upper two fifths, one beside the other.
    let split = whole.top() + 0.42 * whole.height();
    let button = if left { Rect::from_min_max(whole.min, pos2(middle.x, split)) } else { Rect::from_min_max(pos2(middle.x, whole.top()), pos2(whole.right(), split)) };
    let corners = if left { CornerRadius { nw: round, ne: 0, sw: 0, se: 0 } } else { CornerRadius { nw: 0, ne: round, sw: 0, se: 0 } };
    painter.rect_filled(button, corners, held);
    painter.rect_stroke(whole, CornerRadius::same(round), line, StrokeKind::Inside);
    painter.line_segment([pos2(whole.left(), split), pos2(whole.right(), split)], line);
    painter.line_segment([pos2(middle.x, whole.top()), pos2(middle.x, split)], line);
}

/// The cap of a key with corners as round as that, and a soft shadow below it.
fn cap(painter: &Painter, face: Rect, colour: Color32, round: f32, unit: f32) {
    painter.rect_filled(face.translate(vec2(0.0, 1.5 * unit)).expand(0.5 * unit), round, Color32::from_black_alpha(80));
    painter.rect_filled(face, round, colour);
}

/// A bar that is filled so far, with its right end there.
fn bar(painter: &Painter, right: Pos2, share: f32, colour: Color32, unit: f32) {
    let whole = Rect::from_min_max(right - vec2(BAR[0], BAR[1]) * unit, right);
    painter.rect_filled(whole.expand(unit), 2.0 * unit, Color32::from_black_alpha(130));
    let filled = Rect::from_min_max(whole.min, pos2(whole.left() + whole.width() * share.clamp(0.0, 1.0), whole.bottom()));
    painter.rect_filled(filled, 1.5 * unit, colour);
}

impl List {
    /// Draws it with its lower right corner there. Without somebody he has turned to it goes.
    pub fn draw(&mut self, painter: &Painter, corner: Pos2, unit: f32, now: Option<(Prompts, Option<Fight>)>, seconds: f32) {
        let holds = now.is_some();
        self.share = (self.share + if holds { seconds } else { -seconds } / COMES).clamp(0.0, 1.0);
        if holds {
            self.last = now;
        }
        let Some((prompts, fight)) = self.last.as_ref().filter(|_| self.share > 0.0) else { return };
        let mut fades = painter.clone();
        fades.multiply_opacity(self.share);
        let painter = &fades;
        // The caps stand below each other at the right edge, and the words end beside them.
        let middles = corner.x - 0.5 * CAP * unit;
        let words = corner.x - (CAP + APART) * unit;
        let mut wide: f32 = 0.0;
        // From the bottom up: in a fight how the other one is, who it is, the line, and what the
        // keys do.
        let mut low = corner.y;
        if let Some(([_, _, theirs], _)) = fight {
            bar(painter, pos2(corner.x - (HELD + APART) * unit, low - unit), *theirs, THEIRS, unit);
            low -= (BAR[1] + BETWEEN) * unit;
        }
        // The cap of the mouse is lighter while its button is held.
        let kind = painter.layout_no_wrap(prompts.kind.clone(), bold(WORD * unit), WHITE);
        let middle = low - 0.5 * (HELD + 4.0) * unit;
        let face = Rect::from_center_size(pos2(corner.x - 0.5 * HELD * unit, middle), vec2(HELD, HELD) * unit);
        let ends = face.left() - APART * unit;
        wide = wide.max(corner.x - ends + kind.size().x);
        write(painter, pos2(ends - kind.size().x, middle - 0.5 * kind.size().y), kind, WHITE, unit);
        cap(painter, face, Color32::from_white_alpha(if holds { 120 } else { 60 }), ROUND * unit, unit);
        painter.rect_stroke(face, ROUND * unit, Stroke::new(1.4 * unit, WHITE.gamma_multiply(if holds { 0.95 } else { 0.6 })), StrokeKind::Inside);
        let points = caps::hands() == Hands::Keys;
        if points {
            mouse(painter, face.center(), false, [WHITE, DARK.gamma_multiply(0.8)], unit);
        } else {
            let letters = painter.layout_no_wrap(caps::cap("Right mouse").says.into(), bold(LETTER * unit), WHITE);
            painter.galley(face.center() - 0.5 * letters.size(), letters, WHITE);
        }
        low -= (HELD + 4.0 + RULE) * unit;
        let (from, to) = (pos2(corner.x - self.wide.max(90.0 * unit), low), pos2(corner.x, low));
        painter.line_segment([from + vec2(0.0, unit), to + vec2(0.0, unit)], Stroke::new(THICK * unit, Color32::from_black_alpha(90)));
        painter.line_segment([from, to], Stroke::new(THICK * unit, WHITE.gamma_multiply(0.8)));
        low -= RULE * unit;
        for Offer { does, open } in prompts.offers.iter().rev() {
            let (word, key) = says(*does);
            let word = match *does {
                Does::Buys(rusos) | Does::Sells(rusos) | Does::Books(rusos) => format!("{word} for {}", written(rusos)),
                _ => word.into(),
            };
            // A blow is on its way to him: now is the time for his guard.
            let warned = *does == Does::Guard && fight.is_some_and(|it| it.1);
            let colour = if warned { WARNS } else if *open { WHITE } else { GREY };
            let middle = low - 0.5 * LINE * unit;
            let galley = painter.layout_no_wrap(word, bold(WORD * unit), colour);
            let light = colour.gamma_multiply(if *open || warned { 0.96 } else { 0.75 });
            let mut ends = words;
            let key = match key {
                Cap::Click if points => None,
                Cap::Click => Some("Left mouse"),
                Cap::Key(key) => Some(key),
            };
            if let Some(own) = key.map(caps::cap) {
                let letter = painter.layout_no_wrap(own.says.into(), bold(LETTER * unit), DARK);
                let across = if own.round { CAP * unit } else { (letter.size().x + 2.0 * BESIDE * unit).max(CAP * unit) };
                let face = Rect::from_min_max(pos2(corner.x - across, middle - 0.5 * CAP * unit), pos2(corner.x, middle + 0.5 * CAP * unit));
                ends = face.left() - APART * unit;
                cap(painter, face, light, if own.round { 0.5 * CAP } else { ROUND } * unit, unit);
                painter.galley(face.center() - 0.5 * letter.size(), letter, DARK);
            } else {
                let face = Rect::from_center_size(pos2(middles, middle), vec2(CAP, CAP) * unit);
                cap(painter, face, light, ROUND * unit, unit);
                mouse(painter, face.center(), true, [light, DARK], ON_KEY * unit);
            }
            wide = wide.max(corner.x - ends + galley.size().x);
            write(painter, pos2(ends - galley.size().x, middle - 0.5 * galley.size().y), galley, colour, unit);
            low -= LINE * unit;
        }
        self.wide = wide.max((BAR[0] + CAP + APART) * unit * f32::from(fight.is_some()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(does: &[(Does, bool)]) -> Option<(Prompts, Option<Fight>)> {
        Some((Prompts { kind: "Stranger".into(), offers: does.iter().map(|&(does, open)| Offer { does, open }).collect() }, None))
    }

    #[test]
    fn it_comes_and_goes_softly() {
        let ctx = egui::Context::default();
        crate::ui::set_style(&ctx);
        let mut list = List::default();
        let greets = offered(&[(Does::Says(Prompt::Greet), true), (Does::Antagonize, true)]);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let at = ui.max_rect().right_bottom();
            list.draw(ui.painter(), at, 1.0, greets.clone(), 0.08);
            assert!(0.0 < list.share && list.share < 1.0);
            list.draw(ui.painter(), at, 1.0, greets.clone(), 0.2);
            assert!(list.share == 1.0 && (100.0..190.0).contains(&list.wide), "it is {} wide", list.wide);
            // It still says what it said while it goes.
            list.draw(ui.painter(), at, 1.0, None, 0.08);
            assert!(list.share > 0.0 && list.last == greets);
            list.draw(ui.painter(), at, 1.0, None, 0.2);
            assert_eq!(list.share, 0.0);
        });
        output.textures_delta.clear();
    }

    #[test]
    fn every_action_has_a_word_and_a_key() {
        let all = [Prompt::Greet, Prompt::Respond, Prompt::Talk, Prompt::Goodbye, Prompt::Thanks, Prompt::Defuse].map(Does::Says);
        let all = all.into_iter().chain([Does::Antagonize, Does::Strike, Does::Counter, Does::Guard, Does::Dodge, Does::Lead, Does::Buys(0), Does::Sells(0), Does::Books(0), Does::Browses]);
        for does in all {
            let (word, cap) = says(does);
            assert!(!word.is_empty() && word.chars().next().is_some_and(char::is_uppercase), "{does:?}");
            // A friendly word is always the same key, and only a blow is the mouse.
            assert_eq!(cap == Cap::Key("R"), matches!(does, Does::Says(_)), "{does:?}");
            assert_eq!(cap == Cap::Click, matches!(does, Does::Strike | Does::Counter), "{does:?}");
        }
    }
}
