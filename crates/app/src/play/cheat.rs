//! The field for cheat codes: a card of dark glass in the lower middle, only until he has entered
//! one. Until then all that he presses is for the field, and the world goes on without it.

use egui::{
    Align2, Color32, CursorIcon, Event, FontId, Frame, Id, InputState, Key, KeyboardShortcut, LayerId, Modifiers, Order, Rect, RichText,
    TextEdit, Ui, UiBuilder, Vec2, pos2, vec2,
};

use studio_play::cheat::CODES;

use super::banner::{glass, unit};
use super::weather;

/// Opens it, and closes it again.
pub const OPENS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL.plus(Modifiers::SHIFT), Key::C);

/// How large it is, and how far its words stay from its sides. The window is 900 of these units high.
const SIZE: Vec2 = vec2(330.0, 48.0);
const EDGE: f32 = 18.0;

/// All that he can type: what Play knows, and in a line of its own the weather, which is up to the app.
pub fn codes() -> String {
    [&CODES.map(|it| it.0)[..], &weather::CODES.map(|it| it.0)].map(|it| it.join("   ")).join("\n")
}

/// Whether those keys go down right now.
pub fn opens(input: &InputState) -> bool {
    input.events.iter().any(|it| match it {
        Event::Key { key, pressed: true, repeat: false, modifiers, .. } => *key == OPENS.logical_key && modifiers.matches_logically(OPENS.modifiers),
        _ => false,
    })
}

/// Draws it on top of everything else, and lets him type.
pub fn draw(ui: &mut Ui, typed: &mut String) {
    let whole = ui.max_rect();
    let unit = unit(whole.height());
    let rect = Rect::from_center_size(pos2(whole.center().x, whole.bottom() - 0.2 * whole.height()), SIZE * unit);
    let layer = LayerId::new(Order::Foreground, Id::unique("cheat code"));
    let mut own = ui.new_child(UiBuilder::new().layer_id(layer).max_rect(rect));
    glass(own.painter(), rect, 15.0, unit, None);
    own.visuals_mut().text_cursor.stroke.color = Color32::WHITE;
    let font = FontId::proportional(19.0 * unit);
    let field = TextEdit::singleline(typed)
        .hint_text(RichText::new("Cheat code").font(font.clone()).color(Color32::from_white_alpha(120)))
        .font(font)
        .text_color(Color32::WHITE)
        .align(Align2::LEFT_CENTER)
        .frame(Frame::NONE)
        .char_limit(32);
    own.put(rect.shrink2(vec2(EDGE * unit, 0.0)), field).request_focus();
    // Another one would bring back the pointer, which Play has caught.
    ui.ctx().set_cursor_icon(CursorIcon::Default);
}
